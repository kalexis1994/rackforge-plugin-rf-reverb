"use strict";

const protocol = "rackforge.plugin.web@1";
const calls = new Map();
const widgets = new Map();
const queued = new Map();
const statusLine = document.querySelector("#status");
const rooms = document.querySelector("#rooms");
const programs = document.querySelector("#programs");
let sequence = 0;
let selected = null;
let catalogKey = "";
let reading = 0;
let sending = null;
let activeIndex = null;
let changingRoom = false;
let loaded = false;

function post(data) {
  parent.postMessage({ protocol, ...data }, location.origin);
}

function request(method, params = {}) {
  const id = "rf-reverb-" + ++sequence;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      calls.delete(id);
      reject(new Error("RackForge did not respond in time."));
    }, 8000);
    calls.set(id, message => {
      clearTimeout(timer);
      if (message.ok) resolve(message.result);
      else reject(new Error(message.error || "RackForge could not apply the change."));
    });
    post({ kind: "request", request_id: id, method, params });
  });
}

function paint(index, value) {
  const widget = widgets.get(index);
  if (!widget || !Number.isFinite(value)) return;
  widget.input.value = value;
  if (document.activeElement !== widget.number) widget.number.value = widget.input.value;
  widget.input.setAttribute("aria-valuetext", formatValue(widget.input.value, widget.unit));
}

async function sendValues() {
  while (queued.size) {
    const [index, value] = queued.entries().next().value;
    queued.delete(index);
    activeIndex = index;
    try {
      const result = await request("plugin.set_parameter", { parameter_index: index, value });
      if (!queued.has(index)) paint(index, result.value);
      statusLine.textContent = "";
    } catch (error) {
      statusLine.textContent = error.message;
      if (!queued.has(index)) await readValues(false);
    } finally {
      activeIndex = null;
    }
  }
}

function formatValue(value, unit) {
  return unit === "%" ? value + "%" : value + " " + unit;
}

function addControl(parameter, group) {
  const fragment = document.querySelector("#control").content.cloneNode(true);
  const label = fragment.querySelector("label");
  const input = fragment.querySelector('input[type="range"]');
  const number = fragment.querySelector('input[type="number"]');
  const { index, kind } = parameter;
  input.id = parameter.id;
  input.min = kind.minimum;
  input.max = kind.maximum;
  input.step = kind.step;
  input.dataset.parameterIndex = index;
  label.htmlFor = input.id;
  label.textContent = parameter.name;
  number.min = input.min;
  number.max = input.max;
  number.step = input.step;
  number.setAttribute("aria-label", parameter.name + " value (" + kind.unit + ")");
  fragment.querySelector(".unit").textContent = kind.unit;
  const ends = fragment.querySelectorAll(".limits span");
  ends[0].textContent = formatValue(kind.minimum, kind.unit);
  ends[1].textContent = formatValue(kind.maximum, kind.unit);
  function write(value) {
    paint(index, value);
    queued.set(index, value);
    if (!sending) sending = sendValues().finally(() => { sending = null; });
  }
  input.oninput = () => write(input.valueAsNumber);
  number.onchange = () => {
    if (number.value !== "" && number.validity.valid) write(number.valueAsNumber);
    number.value = input.value;
  };
  number.onblur = () => { number.value = input.value; };
  number.onkeydown = event => { if (event.key === "Enter") number.blur(); };
  group.append(fragment);
  widgets.set(index, { input, number, unit: kind.unit });
}

async function readValues(clearStatus = true) {
  const revision = ++reading;
  try {
    const data = await request("plugin.parameters");
    if (revision !== reading) return;
    if (!widgets.size) {
      for (const page of data.schema.pages) {
        const group = document.createElement("fieldset");
        const title = document.createElement("legend");
        title.textContent = page.name;
        group.append(title);
        document.querySelector("#controls").append(group);
        for (const parameter of data.schema.parameters.filter(p => p.page === page.id)) {
          addControl(parameter, group);
        }
      }
    }
    for (const { index, value } of data.values) {
      if (!queued.has(index) && (activeIndex !== index || !clearStatus)) paint(index, value);
    }
    loaded = true;
    if (clearStatus) statusLine.textContent = "";
  } catch (error) {
    statusLine.textContent = error.message;
  }
  rooms.disabled = !loaded || changingRoom;
}

function showSelection() {
  programs.value = selected ?? "";
}

function showRooms(instance) {
  const sounds = instance.sounds || [];
  const banks = instance.banks || [];
  const key = JSON.stringify([banks, sounds.map(({ id, name, bank }) => [id, name, bank])]);
  if (catalogKey !== key) {
    catalogKey = key;
    const groups = new Map();
    programs.replaceChildren();
    for (const sound of sounds) {
      const bank = banks.find(bank => bank.id === sound.bank);
      if (bank && !groups.has(bank.id)) {
        const group = document.createElement("optgroup");
        group.label = bank.name;
        programs.append(group);
        groups.set(bank.id, group);
      }
      (groups.get(sound.bank) || programs).append(new Option(sound.name, sound.id));
    }
  }
  selected = instance.selected_sound_id;
  if (!changingRoom) showSelection();
}

programs.onchange = async event => {
  const id = event.target.value;
  changingRoom = true;
  rooms.disabled = true;
  for (const { input, number } of widgets.values()) input.disabled = number.disabled = true;
  try {
    await sending;
    await request("plugin.select_sound", { sound_id: id });
    selected = id;
    await readValues();
  } catch (error) {
    statusLine.textContent = error.message;
  } finally {
    changingRoom = false;
    rooms.disabled = !loaded;
    for (const { input, number } of widgets.values()) input.disabled = number.disabled = false;
    showSelection();
  }
};

window.addEventListener("message", event => {
  const message = event.data;
  if (event.source !== parent || event.origin !== location.origin || message?.protocol !== protocol) return;
  if (message.kind === "response") {
    calls.get(message.request_id)?.(message);
    calls.delete(message.request_id);
  } else if (message.kind === "context" && message.instance) {
    const previous = selected;
    showRooms(message.instance);
    if (!loaded || (previous !== selected && !changingRoom)) void readValues();
  } else if (message.kind === "parameter_changed") {
    if (!queued.has(message.parameter_index) && activeIndex !== message.parameter_index) {
      paint(message.parameter_index, message.value);
    }
  }
});
post({ kind: "ready" });
