import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";

const read = (path) => readFileSync(new URL("../" + path, import.meta.url));
const catalog = JSON.parse(read("package/metadata/presets.json")).presets;
const params = JSON.parse(read("package/metadata/parameters.json")).parameters;
const wasm = await WebAssembly.compile(
  read("target/wasm32-unknown-unknown/release/rf_reverb.wasm"),
);
const previous =
  process.argv[2] && (await WebAssembly.compile(readFileSync(process.argv[2])));

function instance(module, rate, preset) {
  const e = new WebAssembly.Instance(module).exports;
  assert.equal(e.rackforge_initialize(), 0);
  const transfer = () =>
    new Uint8Array(e.memory.buffer, e.rackforge_transfer_ptr(), 4096);
  transfer().set(Buffer.from(preset));
  assert.equal(e.rackforge_load_preset(preset.length), 0);
  assert.equal(e.rackforge_prepare(rate, 256, 2, 2), 0);
  return {
    get: (i) => e.rackforge_get_parameter(i),
    set: (i, v) => assert.equal(e.rackforge_set_parameter(i, v), 0),
    save() {
      const length = e.rackforge_save_state();
      assert.ok(length > 0);
      return transfer().slice(0, length);
    },
    load(data) {
      transfer().set(data);
      return e.rackforge_load_state(data.length);
    },
    render(frames) {
      assert.equal(e.rackforge_reset(), 0);
      const ir = new Float32Array(frames * 2);
      for (let i = 0; i < frames; i += 256) {
        const n = Math.min(256, frames - i);
        const input = new Float32Array(
          e.memory.buffer,
          e.rackforge_input_ptr(),
          n * 2,
        );
        input.fill(0);
        if (i === 0) {
          input[0] = 0.75;
          input[1] = -0.25;
        }
        assert.equal(e.rackforge_process(n, 2, 2, 0, 0), 0);
        ir.set(
          new Float32Array(e.memory.buffer, e.rackforge_output_ptr(), n * 2),
          i * 2,
        );
      }
      return ir;
    },
  };
}

const responses = new Set();
for (const [position, { id }] of catalog.entries()) {
  const fx = instance(wasm, 48000, id);
  for (const { index, kind } of params)
    assert.ok(fx.get(index) >= kind.minimum && fx.get(index) <= kind.maximum);
  const ir = fx.render(48000);
  assert.ok(
    ir.every(Number.isFinite) && ir.subarray(2).some((x) => x !== 0),
    id,
  );
  responses.add(Buffer.from(ir.buffer).toString("base64"));
  for (const { index, kind } of params) fx.set(index, kind.maximum);
  const snapshot = fx.save();
  const restored = instance(wasm, 48000, catalog[0].id);
  assert.equal(restored.load(snapshot), 0);
  assert.deepEqual(restored.save(), snapshot);
  if (previous && position < 3) {
    const old = instance(previous, 48000, id);
    assert.deepEqual(ir, old.render(48000), id + " original impulse response");
    old.set(0, 42);
    old.set(1, 137);
    assert.equal(restored.load(old.save()), 0);
    assert.equal(restored.get(0), 42);
    assert.equal(restored.get(1), 137);
    for (const { index, kind } of params.slice(2))
      assert.equal(restored.get(index), kind.default);
  }
}
assert.equal(responses.size, catalog.length);

const id = catalog[1].id;
for (const rate of [8000, 44100, 48000, 96000, 192000]) {
  const fx = instance(wasm, rate, id);
  fx.set(0, 100);
  const original = fx.render(rate);
  for (const { index, kind } of params) {
    const initial = fx.get(index);
    fx.set(index, initial === kind.minimum ? kind.maximum : kind.minimum);
    const changed = fx.render(rate);
    assert.ok(
      changed.every(Number.isFinite) &&
        changed.some((v, i) => v !== original[i]),
      "parameter " + index,
    );
    fx.set(index, initial);
  }
  fx.set(2, 20);
  const shifted = fx.render(rate);
  const offset = Math.round(rate * 0.02) * 2;
  const peakDifference = shifted.reduce(
    (max, x, i) =>
      Math.max(max, Math.abs(x - (i < offset ? 0 : original[i - offset]))),
    0,
  );
  assert.ok(peakDifference < 0.0001, "wet pre-delay " + peakDifference);
  fx.set(5, 0);
  const mono = fx.render(rate);
  assert.ok(mono.every((x, i) => i % 2 || x === mono[i + 1]));
  fx.set(3, 0);
  fx.set(4, 0);
  assert.ok(fx.render(rate).every((x) => x === 0));
}
console.log(
  "Verified factory responses, parameter ranges, wet routing, pre-delay, width and state at five rates.",
);
