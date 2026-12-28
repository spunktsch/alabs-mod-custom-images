import initUi, { WebUiApp } from "./pkg/aidadx_web.js";

const statusEl = document.getElementById("status");
const pillEl = document.getElementById("dwarf-pill");
const labelEl = document.getElementById("dwarf-label");
const rigSelect = document.getElementById("rig-select");
const saveRigBtn = document.getElementById("save-rig-btn");
const saveDialog = document.getElementById("save-dialog");
const saveForm = document.getElementById("save-form");
const saveCancel = document.getElementById("save-cancel");
const rigNameInput = document.getElementById("rig-name-input");
const modelInput = document.getElementById("model-input");
const irInput = document.getElementById("ir-input");
const canvas = document.getElementById("aida-canvas");
const stage = document.getElementById("stage");
const dropOverlay = document.getElementById("drop-overlay");

let ui = null;
let dragDepth = 0;

function setStatus(msg) {
  statusEl.textContent = msg;
}

async function postJson(url, payload) {
  try {
    const res = await fetch(url, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    return res.ok ? await res.json() : null;
  } catch (_) {
    return null;
  }
}

function sendParam(id, value) {
  if (!Number.isFinite(value)) return;
  postJson("/api/param", { id, value });
}

function applySnapshot(snap) {
  if (!snap) return;
  pillEl.dataset.online = snap.hmi_connected ? "true" : "false";
  labelEl.textContent = snap.hmi_connected ? "DWARF LIVE" : "DWARF DAEMON";

  if (Array.isArray(snap.rigs)) {
    const currentVal = String(snap.active_rig_index ?? 0);
    rigSelect.innerHTML = "";
    snap.rigs.forEach((name, idx) => {
      const opt = document.createElement("option");
      opt.value = String(idx);
      opt.textContent = `${String(idx + 1).padStart(2, "0")} ${name}`;
      if (String(idx) === currentVal) opt.selected = true;
      rigSelect.appendChild(opt);
    });
  }

  if (!ui) return;

  if (snap.model_input_size !== undefined) {
    ui.set_model_input_size(Number(snap.model_input_size));
  }
  if (snap.meter_in_pct !== undefined || snap.meter_out_pct !== undefined) {
    ui.set_meters(Number(snap.meter_in_pct || 0) / 100, Number(snap.meter_out_pct || 0) / 100);
  }
  if (Array.isArray(snap.models) && snap.models.length > 0 && ui.set_active_file_name) {
    ui.set_active_file_name("model", snap.models[snap.models.length - 1]);
  }
  if (Array.isArray(snap.cabinets) && snap.cabinets.length > 0 && ui.set_active_file_name) {
    ui.set_active_file_name("cabinet", snap.cabinets[snap.cabinets.length - 1]);
  }

  if (snap.params) {
    for (const [k, v] of Object.entries(snap.params)) {
      const id = Number(k);
      const val = Number(v);
      if (id === 17) {
        ui.set_bypass(val >= 0.5);
      } else if (id <= 23) {
        ui.set_param(id, val);
      } else if (ui.set_extended_param) {
        ui.set_extended_param(id, val);
      }
    }
  }
}

async function uploadFile(file, forcedSlot) {
  const lower = file.name.toLowerCase();
  const slot = forcedSlot || (lower.endsWith(".json") || lower.endsWith(".aidax") ? "model" : "cabinet");
  const endpoint = slot === "model" ? "/api/upload/model" : "/api/upload/cabinet";
  setStatus(`Uploading ${slot}: ${file.name}…`);
  try {
    const buf = await file.arrayBuffer();
    const res = await fetch(`${endpoint}?name=${encodeURIComponent(file.name)}`, {
      method: "POST",
      headers: { "Content-Type": "application/octet-stream" },
      body: buf,
    });
    if (res.ok) {
      if (ui?.set_active_file_name) ui.set_active_file_name(slot, file.name);
      setStatus(`Loaded ${slot} on Dwarf: ${file.name}`);
      const stRes = await fetch("/api/state");
      if (stRes.ok) applySnapshot(await stRes.json());
    } else {
      setStatus(`Upload failed (HTTP ${res.status})`);
    }
  } catch (err) {
    setStatus(`Upload error: ${err}`);
  }
}

function syncCanvasSize() {
  if (!ui) return;
  const dpr = window.devicePixelRatio || 1;
  const rect = canvas.getBoundingClientRect();
  const w = Math.max(1, Math.round(rect.width * dpr));
  const h = Math.max(1, Math.round(rect.height * dpr));
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  ui.resize(w, h, dpr);
}

function wireCanvasEvents() {
  const toCss = (ev) => {
    const rect = canvas.getBoundingClientRect();
    return [ev.clientX - rect.left, ev.clientY - rect.top];
  };
  canvas.addEventListener("pointermove", (ev) => {
    const [x, y] = toCss(ev);
    ui.on_pointer_move(x, y);
  });
  canvas.addEventListener("pointerdown", (ev) => {
    canvas.setPointerCapture(ev.pointerId);
    const [x, y] = toCss(ev);
    ui.on_pointer_button(x, y, ev.button, true);
  });
  canvas.addEventListener("pointerup", (ev) => {
    const [x, y] = toCss(ev);
    ui.on_pointer_button(x, y, ev.button, false);
  });
  canvas.addEventListener("pointerleave", () => ui.on_pointer_leave());
  canvas.addEventListener("contextmenu", (ev) => ev.preventDefault());
  canvas.addEventListener(
    "wheel",
    (ev) => {
      ev.preventDefault();
      ui.on_wheel(-ev.deltaX, -ev.deltaY);
    },
    { passive: false }
  );
  window.addEventListener("keydown", (ev) => {
    if (ev.key === "Shift") ui.on_shift(true);
    else if (ui.on_key) ui.on_key(ev.key, true);
  });
  window.addEventListener("keyup", (ev) => {
    if (ev.key === "Shift") ui.on_shift(false);
    else if (ui.on_key) ui.on_key(ev.key, false);
  });
}

function wireUiChrome() {
  modelInput.addEventListener("change", () => {
    if (modelInput.files?.[0]) uploadFile(modelInput.files[0], "model");
    modelInput.value = "";
  });
  irInput.addEventListener("change", () => {
    if (irInput.files?.[0]) uploadFile(irInput.files[0], "cabinet");
    irInput.value = "";
  });

  stage.addEventListener("dragenter", (ev) => {
    ev.preventDefault();
    dragDepth += 1;
    dropOverlay.classList.add("visible");
  });
  stage.addEventListener("dragover", (ev) => ev.preventDefault());
  stage.addEventListener("dragleave", () => {
    dragDepth = Math.max(0, dragDepth - 1);
    if (dragDepth === 0) dropOverlay.classList.remove("visible");
  });
  stage.addEventListener("drop", (ev) => {
    ev.preventDefault();
    dragDepth = 0;
    dropOverlay.classList.remove("visible");
    const f = ev.dataTransfer?.files?.[0];
    if (f) uploadFile(f, null);
  });

  rigSelect.addEventListener("change", async () => {
    const updated = await postJson("/api/rig/select", { index: Number(rigSelect.value) || 0 });
    if (updated) applySnapshot(updated);
  });

  saveRigBtn.addEventListener("click", () => {
    const cur = rigSelect.selectedOptions[0]?.textContent?.replace(/^\d+\s+/, "") || "Custom Rig";
    rigNameInput.value = cur;
    saveDialog.showModal();
  });
  saveCancel.addEventListener("click", () => saveDialog.close());
  saveForm.addEventListener("submit", async () => {
    const name = rigNameInput.value.trim();
    if (!name) return;
    const updated = await postJson("/api/rig/save", { name });
    if (updated) applySnapshot(updated);
  });
}

function frameLoop() {
  if (!ui) return;
  try {
    const json = ui.render_frame();
    const events = JSON.parse(json);
    for (const ev of events) {
      if (ev.kind === "param_changed") {
        sendParam(ev.index, ev.plain_value);
      } else if (ev.kind === "extended_param_changed") {
        sendParam(ev.id, ev.plain_value);
      } else if (ev.kind === "bypass_changed") {
        sendParam(17, ev.bypassed ? 1.0 : 0.0);
      } else if (ev.kind === "request_file_open") {
        if (ev.slot === "model") modelInput.click();
        else if (ev.slot === "cabinet") irInput.click();
      }
    }
  } catch (err) {
    setStatus(`Render error: ${err}`);
    return;
  }
  requestAnimationFrame(frameLoop);
}

async function main() {
  wireUiChrome();
  await initUi();
  const dpr = window.devicePixelRatio || 1;
  ui = await WebUiApp.create(canvas, dpr);
  syncCanvasSize();
  window.addEventListener("resize", syncCanvasSize);
  wireCanvasEvents();

  try {
    const res = await fetch("/api/state");
    if (res.ok) applySnapshot(await res.json());
  } catch (_) {}

  if (typeof EventSource !== "undefined") {
    const es = new EventSource("/api/events");
    es.onmessage = (ev) => {
      try {
        const data = JSON.parse(ev.data);
        if (data.type === "state") applySnapshot(data);
      } catch (_) {}
    };
  }

  setStatus(navigator.gpu ? "AIDA-X Rust WASM (WebGPU)" : "AIDA-X Rust WASM (WebGL2)");
  requestAnimationFrame(frameLoop);
}

main().catch((err) => setStatus(`WASM Init failed: ${err}`));
