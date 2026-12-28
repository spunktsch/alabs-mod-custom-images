import initUi, { WebUiApp } from "./pkg/aidadx_web.js?v=4";

const MAX_UPLOAD_BYTES = 16 * 1024 * 1024;

const statusEl = document.getElementById("status");
const pillEl = document.getElementById("dwarf-pill");
const labelEl = document.getElementById("dwarf-label");
const rigSelect = document.getElementById("rig-select");
const saveRigBtn = document.getElementById("save-rig-btn");
const saveDialog = document.getElementById("save-dialog");
const saveForm = document.getElementById("save-form");
const saveCancel = document.getElementById("save-cancel");
const saveSubmit = document.getElementById("save-submit");
const saveErrorEl = document.getElementById("save-error");
const rigNameInput = document.getElementById("rig-name-input");
const modelInput = document.getElementById("model-input");
const irInput = document.getElementById("ir-input");
const midiInput = document.getElementById("midi-input");
const canvas = document.getElementById("aida-canvas");
const stage = document.getElementById("stage");
const stageOverlay = document.getElementById("stage-overlay");
const stageOverlayMsg = document.getElementById("stage-overlay-msg");
const reloadUiBtn = document.getElementById("reload-ui-btn");
const dropOverlay = document.getElementById("drop-overlay");

let ui = null;
let es = null;
let dragDepth = 0;
let statusTimer = null;
let lastRigsSignature = "";
let lastActiveRigIndex = 0;
let lastPointerPos = [0, 0];
let activePointerId = null;

const recentLocalEdits = new Map();
const lastRemoteParams = new Map();

function setNotice(msg, tone = "neutral", autoClearMs = 3500) {
  if (statusTimer) {
    clearTimeout(statusTimer);
    statusTimer = null;
  }
  statusEl.textContent = msg;
  statusEl.dataset.tone = tone;
  if (msg && autoClearMs > 0) {
    statusTimer = setTimeout(() => {
      statusEl.textContent = "";
      statusEl.dataset.tone = "neutral";
    }, autoClearMs);
  }
}

function setLinkState(state, text, title) {
  pillEl.dataset.state = state;
  labelEl.textContent = text;
  if (title) pillEl.title = title;
}

function showStageError(msg) {
  stageOverlayMsg.textContent = msg;
  reloadUiBtn.hidden = false;
  stageOverlay.hidden = false;
}

async function postJson(url, payload) {
  try {
    const res = await fetch(url, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    let data = null;
    try {
      data = await res.json();
    } catch (_) {}
    if (!res.ok) {
      return {
        ok: false,
        status: res.status,
        data,
        error: data?.error || `HTTP ${res.status}`,
      };
    }
    return { ok: true, status: res.status, data, error: null };
  } catch (err) {
    return { ok: false, status: 0, data: null, error: String(err) };
  }
}

async function fetchState() {
  try {
    const res = await fetch("/api/state", { cache: "no-store" });
    if (!res.ok) return false;
    applySnapshot(await res.json());
    return true;
  } catch (_) {
    return false;
  }
}

async function sendParam(id, value) {
  if (!Number.isFinite(value)) return;
  recentLocalEdits.set(id, performance.now());
  lastRemoteParams.set(id, value);
  const res = await postJson("/api/param", { id, value });
  if (!res.ok) {
    lastRemoteParams.delete(id);
    setNotice(`Parameter sync failed (${res.error})`, "error", 4000);
    fetchState();
  }
}

function applySnapshot(snap) {
  if (!snap) return;

  if (snap.hmi_connected) {
    setLinkState("live", "DWARF LIVE", "MOD Dwarf hardware connected");
  } else {
    setLinkState("reconnecting", "PEDAL LINK", "Daemon reachable; waiting for MOD Dwarf HMI");
  }

  if (Array.isArray(snap.rigs)) {
    const sig = JSON.stringify(snap.rigs);
    const activeIdx = Number(snap.active_rig_index ?? 0);
    lastActiveRigIndex = activeIdx;

    if (sig !== lastRigsSignature) {
      lastRigsSignature = sig;
      rigSelect.innerHTML = "";
      snap.rigs.forEach((name, idx) => {
        const opt = document.createElement("option");
        opt.value = String(idx);
        opt.textContent = `${String(idx + 1).padStart(2, "0")} ${name}`;
        if (idx === activeIdx) opt.selected = true;
        rigSelect.appendChild(opt);
      });
    } else if (document.activeElement !== rigSelect) {
      const targetVal = String(activeIdx);
      if (rigSelect.value !== targetVal) {
        rigSelect.value = targetVal;
      }
    }
  }

  if (!ui) return;

  if (snap.model_input_size !== undefined) {
    ui.set_model_input_size(Number(snap.model_input_size));
  }
  if (snap.meter_in_pct !== undefined || snap.meter_out_pct !== undefined) {
    ui.set_meters(Number(snap.meter_in_pct || 0) / 100, Number(snap.meter_out_pct || 0) / 100);
  }
  if (snap.gate && ui.set_gate_telemetry) {
    ui.set_gate_telemetry(
      Number(snap.gate.gain_reduction_db || 0),
      Number(snap.gate.key_level_db ?? -120),
      Number(snap.gate.state || 0)
    );
  }
  if (snap.tuner && ui.set_tuner_telemetry) {
    ui.set_tuner_telemetry(
      Number(snap.tuner.freq_hz || 0),
      Number(snap.tuner.cents || 0),
      Number(snap.tuner.clarity || 0),
      Number(snap.tuner.midi_note ?? -1),
      Boolean(snap.tuner.locked)
    );
  }
  if (snap.drums && ui.set_drum_telemetry) {
    ui.set_drum_telemetry(
      Boolean(snap.drums.playing),
      Number(snap.drums.current_step || 0),
      Number(snap.drums.current_bar || 0),
      Number(snap.drums.beat_pulse_counter || 0),
      Number(snap.drums.count_in_remaining || 0),
      Number(snap.drums.active_voices || 0),
      Number(snap.drums.pad_hit_mask || 0)
    );
  }
  if (snap.active_model && ui.set_active_file_name) {
    ui.set_active_file_name("model", snap.active_model);
  }
  if (snap.active_cabinet && ui.set_active_file_name) {
    ui.set_active_file_name("cabinet", snap.active_cabinet);
  }

  if (snap.params) {
    const now = performance.now();
    for (const [k, v] of Object.entries(snap.params)) {
      const id = Number(k);
      const val = Number(v);
      const editedAt = recentLocalEdits.get(id);
      if (editedAt !== undefined && now - editedAt < 250) {
        continue;
      }
      if (lastRemoteParams.get(id) === val) {
        continue;
      }
      lastRemoteParams.set(id, val);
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

function classifyUploadSlot(filename, forcedSlot) {
  if (forcedSlot) return forcedSlot;
  const lower = filename.toLowerCase();
  if (lower.endsWith(".aidax") || lower.endsWith(".json")) return "model";
  if (lower.endsWith(".wav") || lower.endsWith(".flac")) return "cabinet";
  if (lower.endsWith(".mid") || lower.endsWith(".midi")) return "drum_midi";
  return null;
}

async function uploadFile(file, forcedSlot) {
  const slot = classifyUploadSlot(file.name, forcedSlot);
  if (!slot) {
    setNotice("Unsupported file — use .aidax, .json, .wav, .flac, or .mid", "error", 5000);
    return;
  }
  if (file.size > MAX_UPLOAD_BYTES) {
    setNotice(`File too large (max 16 MiB): ${file.name}`, "error", 5000);
    return;
  }

  const endpoint =
    slot === "drum_midi"
      ? "/api/upload/drum-midi"
      : slot === "model"
        ? "/api/upload/model"
        : "/api/upload/cabinet";

  setNotice(`Uploading ${file.name}…`, "neutral", 0);
  try {
    const buf = await file.arrayBuffer();
    const res = await fetch(`${endpoint}?name=${encodeURIComponent(file.name)}`, {
      method: "POST",
      headers: { "Content-Type": "application/octet-stream" },
      body: buf,
    });
    if (res.ok) {
      if (slot !== "drum_midi" && ui?.set_active_file_name) {
        ui.set_active_file_name(slot, file.name);
      }
      setNotice(`Loaded on Dwarf: ${file.name}`, "ok", 3500);
      await fetchState();
    } else {
      let errMsg = `HTTP ${res.status}`;
      try {
        const body = await res.json();
        if (body?.error) errMsg = body.error;
      } catch (_) {}
      setNotice(`Upload failed: ${errMsg}`, "error", 5000);
    }
  } catch (err) {
    setNotice(`Upload error: ${err}`, "error", 5000);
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
    lastPointerPos = [x, y];
    ui.on_pointer_move(x, y);
  });

  canvas.addEventListener("pointerdown", (ev) => {
    canvas.focus({ preventScroll: true });
    activePointerId = ev.pointerId;
    try {
      canvas.setPointerCapture(ev.pointerId);
    } catch (_) {}
    const [x, y] = toCss(ev);
    lastPointerPos = [x, y];
    ui.on_pointer_button(x, y, ev.button, true);
  });

  const releasePointer = (ev) => {
    if (activePointerId !== null && ev.pointerId !== undefined && ev.pointerId !== activePointerId) {
      return;
    }
    activePointerId = null;
    const [x, y] = ev.clientX !== undefined ? toCss(ev) : lastPointerPos;
    ui.on_pointer_button(x, y, ev.button ?? 0, false);
  };

  canvas.addEventListener("pointerup", releasePointer);
  canvas.addEventListener("pointercancel", (ev) => {
    releasePointer(ev);
    ui.on_pointer_leave();
  });
  canvas.addEventListener("lostpointercapture", (ev) => {
    releasePointer(ev);
  });
  canvas.addEventListener("pointerleave", () => {
    if (activePointerId === null) ui.on_pointer_leave();
  });
  canvas.addEventListener("contextmenu", (ev) => ev.preventDefault());

  canvas.addEventListener(
    "wheel",
    (ev) => {
      ev.preventDefault();
      ui.on_wheel(-ev.deltaX, -ev.deltaY);
    },
    { passive: false }
  );

  const canForwardKey = (ev) =>
    document.activeElement === canvas &&
    !saveDialog.open &&
    !ev.metaKey &&
    !ev.ctrlKey &&
    !ev.altKey;

  window.addEventListener("keydown", (ev) => {
    if (!ui || !canForwardKey(ev)) return;
    if (ev.key === "Shift") ui.on_shift(true);
    else if (ui.on_key) ui.on_key(ev.key, true);
  });
  window.addEventListener("keyup", (ev) => {
    if (!ui) return;
    if (ev.key === "Shift") ui.on_shift(false);
    else if (canForwardKey(ev) && ui.on_key) ui.on_key(ev.key, false);
  });
  window.addEventListener("blur", () => {
    if (ui) ui.on_shift(false);
  });
}

function connectEvents() {
  if (es) {
    try {
      es.close();
    } catch (_) {}
    es = null;
  }
  if (typeof EventSource === "undefined") return;

  es = new EventSource("/api/events");
  es.onopen = () => {
    fetchState();
  };
  es.onmessage = (ev) => {
    try {
      const data = JSON.parse(ev.data);
      if (data.type === "state") applySnapshot(data);
    } catch (_) {}
  };
  es.onerror = () => {
    if (!es) return;
    if (es.readyState === EventSource.CLOSED) {
      setLinkState("offline", "OFFLINE", "Connection lost — click to reconnect");
      setNotice("MOD Dwarf offline — click pill to reconnect", "error", 0);
    } else {
      setLinkState("reconnecting", "RECONNECTING…", "Reconnecting to MOD Dwarf…");
    }
  };
}

function wireUiChrome() {
  reloadUiBtn.addEventListener("click", () => window.location.reload());

  pillEl.addEventListener("click", async () => {
    if (pillEl.dataset.state === "live") return;
    setLinkState("reconnecting", "RECONNECTING…", "Checking MOD Dwarf connection…");
    const ok = await fetchState();
    connectEvents();
    if (!ok) {
      setLinkState("offline", "OFFLINE", "Could not reach MOD Dwarf — click to retry");
      setNotice("Could not reach MOD Dwarf", "error", 4000);
    }
  });

  modelInput.addEventListener("change", () => {
    if (modelInput.files?.[0]) uploadFile(modelInput.files[0], "model");
    modelInput.value = "";
  });
  irInput.addEventListener("change", () => {
    if (irInput.files?.[0]) uploadFile(irInput.files[0], "cabinet");
    irInput.value = "";
  });
  midiInput.addEventListener("change", () => {
    if (midiInput.files?.[0]) uploadFile(midiInput.files[0], "drum_midi");
    midiInput.value = "";
  });

  const isFileDrag = (ev) => Array.from(ev.dataTransfer?.types || []).includes("Files");

  stage.addEventListener("dragenter", (ev) => {
    if (!isFileDrag(ev)) return;
    ev.preventDefault();
    dragDepth += 1;
    dropOverlay.classList.add("visible");
  });
  stage.addEventListener("dragover", (ev) => {
    if (!isFileDrag(ev)) return;
    ev.preventDefault();
  });
  stage.addEventListener("dragleave", () => {
    dragDepth = Math.max(0, dragDepth - 1);
    if (dragDepth === 0) dropOverlay.classList.remove("visible");
  });
  stage.addEventListener("drop", (ev) => {
    if (!isFileDrag(ev)) return;
    ev.preventDefault();
    dragDepth = 0;
    dropOverlay.classList.remove("visible");
    const f = ev.dataTransfer?.files?.[0];
    if (f) uploadFile(f, null);
  });

  rigSelect.addEventListener("change", async () => {
    const prevIdx = lastActiveRigIndex;
    const nextIdx = Number(rigSelect.value);
    if (!Number.isFinite(nextIdx)) return;
    rigSelect.disabled = true;
    const res = await postJson("/api/rig/select", { index: nextIdx });
    rigSelect.disabled = false;
    if (res.ok && res.data) {
      lastRemoteParams.clear();
      applySnapshot(res.data);
      setNotice(`Loaded rig: ${res.data.active_rig_name || rigSelect.selectedOptions[0]?.textContent || ""}`, "ok", 2500);
    } else {
      rigSelect.value = String(prevIdx);
      setNotice(`Could not switch rig (${res.error})`, "error", 4000);
    }
  });

  saveRigBtn.addEventListener("click", () => {
    const cur = rigSelect.selectedOptions[0]?.textContent?.replace(/^\d+\s+/, "") || "Custom Rig";
    rigNameInput.value = cur;
    saveErrorEl.textContent = "";
    saveDialog.showModal();
    rigNameInput.select();
  });
  saveCancel.addEventListener("click", () => saveDialog.close());

  if (!("closedBy" in HTMLDialogElement.prototype)) {
    saveDialog.addEventListener("click", (ev) => {
      if (ev.target === saveDialog) saveDialog.close();
    });
  }

  saveForm.addEventListener("submit", async (ev) => {
    ev.preventDefault();
    const name = rigNameInput.value.trim();
    if (!name) {
      saveErrorEl.textContent = "Please enter a rig name.";
      rigNameInput.focus();
      return;
    }
    saveErrorEl.textContent = "";
    saveSubmit.disabled = true;
    saveSubmit.textContent = "Saving…";
    const res = await postJson("/api/rig/save", { name });
    saveSubmit.disabled = false;
    saveSubmit.textContent = "Save";
    if (res.ok && res.data) {
      applySnapshot(res.data);
      saveDialog.close();
      setNotice(`Saved rig: ${name}`, "ok", 3000);
    } else {
      saveErrorEl.textContent = `Save failed: ${res.error}`;
    }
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
      } else if (ev.kind === "drum_audition") {
        postJson("/api/drum/audition", { pad: ev.pad, velocity: ev.velocity });
      } else if (ev.kind === "drum_pattern_changed") {
        fetch("/api/drum/pattern", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: ev.pattern_json,
        })
          .then((r) => {
            if (!r.ok) setNotice(`Drum pattern sync failed (HTTP ${r.status})`, "error", 3500);
          })
          .catch(() => setNotice("Drum pattern sync failed", "error", 3500));
      } else if (ev.kind === "drum_config_changed") {
        fetch("/api/drum/config", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: ev.config_json,
        })
          .then((r) => {
            if (!r.ok) setNotice(`Drum mixer sync failed (HTTP ${r.status})`, "error", 3500);
          })
          .catch(() => setNotice("Drum mixer sync failed", "error", 3500));
      } else if (ev.kind === "request_file_open") {
        if (ev.slot === "model") modelInput.click();
        else if (ev.slot === "cabinet") irInput.click();
        else if (ev.slot === "drum_midi") midiInput.click();
      }
    }
  } catch (err) {
    showStageError(`UI render error: ${err}`);
    return;
  }
  requestAnimationFrame(frameLoop);
}

async function main() {
  wireUiChrome();
  await initUi();
  const dpr = window.devicePixelRatio || 1;
  ui = await WebUiApp.create(canvas, dpr);
  stageOverlay.hidden = true;

  syncCanvasSize();
  if (typeof ResizeObserver !== "undefined") {
    new ResizeObserver(syncCanvasSize).observe(stage);
  }
  window.addEventListener("resize", syncCanvasSize);
  wireCanvasEvents();

  const ok = await fetchState();
  if (!ok) {
    setLinkState("offline", "OFFLINE", "Could not reach MOD Dwarf — click to retry");
  }
  connectEvents();
  requestAnimationFrame(frameLoop);
}

main().catch((err) => showStageError(`WASM UI failed to start: ${err}`));
