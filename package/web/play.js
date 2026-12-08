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
      reject(new Error("RackForge tardó en responder."));
    }, 8000);
    calls.set(id, message => {
      clearTimeout(timer);
      if (message.ok) resolve(message.result);
      else reject(new Error(message.error || "RackForge rechazó el cambio."));
    });
    post({ kind: "request", request_id: id, method, params });
  });
}

function paint(index, value) {
  const widget = widgets.get(index);
  if (!widget || !Number.isFinite(value)) return;
  widget.input.value = value;
  widget.output.value = widget.input.value + " %";
  widget.input.setAttribute("aria-valuetext", widget.output.value);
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

function addControl(parameter) {
  const fragment = document.querySelector("#control").content.cloneNode(true);
  const label = fragment.querySelector("label");
  const input = fragment.querySelector("input");
  const output = fragment.querySelector("output");
  const { index, kind } = parameter;
  input.id = parameter.id;
  input.min = kind.minimum;
  input.max = kind.maximum;
  input.step = kind.step;
  input.dataset.parameterIndex = index;
  label.htmlFor = input.id;
  label.textContent = parameter.name;
  output.setAttribute("for", input.id);
  const ends = fragment.querySelectorAll(".limits span");
  ends[0].textContent = kind.minimum + " %";
  ends[1].textContent = kind.maximum + " %";
  input.oninput = () => {
    const value = input.valueAsNumber;
    paint(index, value);
    queued.set(index, value);
    if (!sending) sending = sendValues().finally(() => { sending = null; });
  };
  document.querySelector("#controls").append(fragment);
  widgets.set(index, { input, output });
}

async function readValues(clearStatus = true) {
  const revision = ++reading;
  try {
    const data = await request("plugin.parameters");
    if (revision !== reading) return;
    for (const parameter of data.schema.parameters) {
      if (!widgets.has(parameter.index)) addControl(parameter);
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
  for (const input of programs.querySelectorAll("input")) input.checked = input.value === selected;
}

function showRooms(instance) {
  const sounds = instance.sounds || [];
  const key = JSON.stringify(sounds.map(({ id, name }) => [id, name]));
  if (catalogKey !== key) {
    catalogKey = key;
    programs.replaceChildren(...sounds.map(sound => {
      const label = document.createElement("label");
      const radio = document.createElement("input");
      radio.type = "radio";
      radio.name = "room";
      radio.value = sound.id;
      const name = document.createElement("span");
      name.textContent = sound.name;
      label.append(radio, name);
      return label;
    }));
  }
  selected = instance.selected_sound_id;
  if (!changingRoom) showSelection();
}

programs.onchange = async event => {
  const id = event.target.value;
  changingRoom = true;
  rooms.disabled = true;
  for (const { input } of widgets.values()) input.disabled = true;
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
    for (const { input } of widgets.values()) input.disabled = false;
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
