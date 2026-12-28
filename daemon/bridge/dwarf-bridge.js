(() => {
  "use strict";

  // Canonical aidadx_core parameter IDs (0..=20) mapped to AIDA-X UI DOM controls
  const KNOB_TO_ID = {
    input: 1,
    param1: 18,
    param2: 19,
    bass: 5,
    mid: 7,
    treble: 11,
    depth: 13,
    presence: 14,
    output: 15
  };

  const TRIM_TO_ID = {
    "trim-alias": 0,
    "trim-bfreq": 6,
    "trim-mfreq": 8,
    "trim-midq": 9,
    "trim-tfreq": 12
  };

  let applyingRemote = false;

  async function postJson(url, payload) {
    try {
      const res = await fetch(url, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload)
      });
      return res.ok ? await res.json() : null;
    } catch (_) {
      return null;
    }
  }

  function sendParam(id, value) {
    if (applyingRemote || !Number.isFinite(value)) return;
    postJson("/api/param", { id, value });
  }

  // Inject compact MOD Dwarf hardware badge, Rig selector & Save Rig <dialog>
  function mountDwarfControls() {
    const topStatus = document.querySelector(".top-status");
    if (!topStatus) return;

    const style = document.createElement("style");
    style.textContent = `
      .dwarf-bar { display: inline-flex; align-items: center; gap: 6px; margin-right: 4px; }
      .dwarf-pill {
        display: inline-flex; align-items: center; gap: 5px;
        height: 28px; padding: 0 9px; border-radius: 6px;
        background: #1f201d; border: 1px solid #3e3f39;
        color: #dbd8ce; font: 700 11px/1 "Barlow Condensed", "Public Sans", sans-serif;
        letter-spacing: 0.06em;
      }
      .dwarf-dot { width: 7px; height: 7px; border-radius: 50%; background: #7e7a70; }
      .dwarf-pill[data-online="true"] .dwarf-dot { background: #9ef902; }
      .dwarf-rig-select {
        height: 28px; padding: 0 8px; border-radius: 4px;
        background: #181816; border: 1px solid #3a3934; color: #dbd8ce;
        font: 500 11px/1 "JetBrains Mono", monospace; accent-color: #9ef902;
      }
      .dwarf-btn {
        height: 28px; padding: 0 10px; border-radius: 4px; cursor: pointer;
        background: #2a3911; border: 1px solid #9ef902; color: #dbd8ce;
        font: 700 11px/1 "Barlow Condensed", "Public Sans", sans-serif;
        letter-spacing: 0.06em;
      }
      .dwarf-btn:hover { background: #364a16; }
      dialog.dwarf-dialog {
        background: #171716; color: #dbd8ce; border: 1px solid #3e3f39;
        border-radius: 10px; padding: 18px 20px; min-width: 300px;
        box-shadow: 0 14px 32px rgba(0,0,0,0.7);
      }
      dialog.dwarf-dialog:modal { overscroll-behavior: contain; }
      dialog.dwarf-dialog::backdrop {
        background: rgba(10, 10, 8, 0.72); overflow: hidden; overscroll-behavior: contain;
      }
      dialog.dwarf-dialog h1 {
        margin: 0 0 12px; font: 700 16px/1.2 "Lexend", sans-serif; color: #9ef902;
      }
      dialog.dwarf-dialog input[type="text"] {
        width: 100%; height: 36px; padding: 0 10px; border-radius: 4px;
        background: #181816; border: 1px solid #3a3934; color: #dbd8ce;
        font: 500 13px/1.2 "JetBrains Mono", monospace; margin-bottom: 14px;
      }
      dialog.dwarf-dialog .dwarf-dialog-actions {
        display: flex; justify-content: flex-end; gap: 8px;
      }
      dialog.dwarf-dialog .dwarf-btn-sec {
        height: 32px; padding: 0 12px; border-radius: 4px; cursor: pointer;
        background: #1f201d; border: 1px solid #3e3f39; color: #dbd8ce;
        font: 700 11px/1 "Public Sans", sans-serif;
      }
      .dwarf-chip-btn {
        display: inline-flex; align-items: center; gap: 5px;
        height: 28px; padding: 0 9px; border-radius: 6px; cursor: pointer;
        background: #1f201d; border: 1px solid #3e3f39; color: #dbd8ce;
        font: 600 11px/1 "JetBrains Mono", monospace;
      }
      .dwarf-chip-btn:hover { border-color: #9ef902; }
      .dwarf-metric-row {
        display: flex; align-items: center; justify-content: space-between;
        gap: 10px; margin: 7px 0; font: 500 12px/1.3 "JetBrains Mono", monospace;
      }
      .dwarf-bar-track {
        flex: 1; height: 8px; border-radius: 4px; background: #10100e;
        border: 1px solid #33322e; overflow: hidden;
      }
      .dwarf-bar-fill { height: 100%; background: #9ef902; transition: width 120ms linear; }
      .dwarf-io-section {
        margin: 10px 0; padding: 10px; border-radius: 6px;
        background: #181816; border: 1px solid #33322e;
      }
      .dwarf-io-section h2 {
        margin: 0 0 8px; font: 700 11px/1.1 "Barlow Condensed", sans-serif;
        letter-spacing: 0.08em; color: #cfc7b2; text-transform: uppercase;
      }
      .dwarf-io-slider { width: 100%; accent-color: #9ef902; }
    `;
    document.head.appendChild(style);

    const wrap = document.createElement("div");
    wrap.className = "dwarf-bar";
    wrap.innerHTML = `
      <span class="dwarf-pill" id="dwarf-hmi-pill" data-online="false" title="MOD Dwarf Hardware Status">
        <span class="dwarf-dot" aria-hidden="true"></span>
        <span id="dwarf-hmi-label">DWARF</span>
      </span>
      <button type="button" class="dwarf-chip-btn" id="dwarf-cpu-btn" title="MOD OS 1.15 CPU Monitor">CPU 0.0%</button>
      <button type="button" class="dwarf-chip-btn" id="dwarf-io-btn" title="MOD OS 1.15 Analog Inputs &amp; Outputs">IN/OUT</button>
      <select class="dwarf-rig-select" id="dwarf-rig-select" aria-label="MOD Dwarf Active Rig"></select>
      <button type="button" class="dwarf-btn" id="dwarf-save-rig-btn">SAVE RIG</button>
    `;
    topStatus.prepend(wrap);

    // MOD OS 1.15 RC2 CPU Monitor Dialog
    const cpuDialog = document.createElement("dialog");
    cpuDialog.id = "dwarf-cpu-dialog";
    cpuDialog.className = "dwarf-dialog";
    cpuDialog.setAttribute("closedby", "any");
    cpuDialog.innerHTML = `
      <h1>CPU Monitor</h1>
      <div class="dwarf-metric-row"><span>DSP Load / Peak</span><strong id="dwarf-cpu-summary">0.0% / 0.0%</strong></div>
      <div class="dwarf-metric-row"><span>SoC / RAM / XRUNs</span><span id="dwarf-cpu-sys">--</span></div>
      <div id="dwarf-cpu-blocks"></div>
      <div class="dwarf-dialog-actions" style="margin-top:12px;">
        <button type="button" class="dwarf-btn-sec" id="dwarf-cpu-reset-btn">RESET PEAK</button>
        <button type="button" class="dwarf-btn" id="dwarf-cpu-close-btn">CLOSE</button>
      </div>
    `;
    document.body.appendChild(cpuDialog);

    // MOD OS 1.15 RC2 Analog Inputs & Outputs Dialog (0..+24 dB in 0.5 dB steps + Max dBu + Levels)
    const ioDialog = document.createElement("dialog");
    ioDialog.id = "dwarf-io-dialog";
    ioDialog.className = "dwarf-dialog";
    ioDialog.setAttribute("closedby", "any");
    ioDialog.innerHTML = `
      <h1>Analog Inputs &amp; Outputs</h1>
      <div class="dwarf-io-section">
        <h2>ANALOG INPUTS (0..+24 dB, 0.5 dB steps)</h2>
        <div class="dwarf-metric-row"><span>Input 1 Gain</span><strong id="dwarf-inl-val">+0.0 dB (Max +12.0 dBu)</strong></div>
        <input class="dwarf-io-slider" id="dwarf-inl-slider" type="range" min="0" max="24" step="0.5" value="0">
        <div class="dwarf-metric-row"><span>Input 2 Gain</span><strong id="dwarf-inr-val">+0.0 dB (Max +12.0 dBu)</strong></div>
        <input class="dwarf-io-slider" id="dwarf-inr-slider" type="range" min="0" max="24" step="0.5" value="0">
        <div class="dwarf-metric-row"><span>Live Input Level</span><span id="dwarf-in-lvl">-96.0 dBFS</span></div>
      </div>
      <div class="dwarf-io-section">
        <h2>ANALOG OUTPUTS</h2>
        <div class="dwarf-metric-row"><span>Line Out Max Level</span><strong id="dwarf-out-max">+12.0 dBu</strong></div>
        <div class="dwarf-metric-row"><span>Live Output Level</span><span id="dwarf-out-lvl">-96.0 dBFS</span></div>
        <div class="dwarf-metric-row"><span>Headphone Gain</span><strong id="dwarf-hp-val">11 / 15</strong></div>
        <input class="dwarf-io-slider" id="dwarf-hp-slider" type="range" min="0" max="15" step="1" value="11">
      </div>
      <div class="dwarf-dialog-actions">
        <button type="button" class="dwarf-btn" id="dwarf-io-close-btn">CLOSE</button>
      </div>
    `;
    document.body.appendChild(ioDialog);

    document.getElementById("dwarf-cpu-btn").addEventListener("click", () => cpuDialog.showModal());
    document.getElementById("dwarf-cpu-close-btn").addEventListener("click", () => cpuDialog.close());
    document.getElementById("dwarf-cpu-reset-btn").addEventListener("click", () => {
      postJson("/api/system/reset-cpu-peak", {});
    });
    document.getElementById("dwarf-io-btn").addEventListener("click", () => ioDialog.showModal());
    document.getElementById("dwarf-io-close-btn").addEventListener("click", () => ioDialog.close());

    document.getElementById("dwarf-inl-slider").addEventListener("input", (e) => {
      const db = Number(e.target.value);
      postJson("/api/system/input-gain", { channel: "left", gain_db: db });
    });
    document.getElementById("dwarf-inr-slider").addEventListener("input", (e) => {
      const db = Number(e.target.value);
      postJson("/api/system/input-gain", { channel: "right", gain_db: db });
    });
    document.getElementById("dwarf-hp-slider").addEventListener("input", (e) => {
      postJson("/api/system/audio-gain", { control: "headphone", value: Number(e.target.value) });
    });

    const dialog = document.createElement("dialog");
    dialog.id = "dwarf-save-dialog";
    dialog.className = "dwarf-dialog";
    dialog.setAttribute("closedby", "any");
    dialog.setAttribute("aria-labelledby", "dwarf-save-title");
    dialog.innerHTML = `
      <h1 id="dwarf-save-title">Save MOD Dwarf Rig</h1>
      <form method="dialog" id="dwarf-save-form">
        <label class="sr-only" for="dwarf-rig-name-input">Rig Name</label>
        <input id="dwarf-rig-name-input" type="text" maxlength="24" placeholder="California Clean" autofocus required>
        <div class="dwarf-dialog-actions">
          <button type="button" class="dwarf-btn-sec" id="dwarf-save-cancel">Cancel</button>
          <button type="submit" class="dwarf-btn">Save</button>
        </div>
      </form>
    `;
    document.body.appendChild(dialog);

    // Progressive fallback for closedby="any" where unsupported (e.g. Safari)
    if (!("closedBy" in HTMLDialogElement.prototype)) {
      const outside = (e) => {
        const r = dialog.getBoundingClientRect();
        return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
      };
      let downOut = false;
      dialog.addEventListener("pointerdown", (e) => { downOut = outside(e); });
      dialog.addEventListener("pointerup", (e) => { if (downOut && outside(e)) dialog.close(); });
    }

    document.getElementById("dwarf-save-rig-btn").addEventListener("click", () => {
      const input = document.getElementById("dwarf-rig-name-input");
      const sel = document.getElementById("dwarf-rig-select");
      input.value = sel.selectedOptions[0]?.textContent || "Custom Rig";
      dialog.showModal();
    });

    document.getElementById("dwarf-save-cancel").addEventListener("click", () => dialog.close());

    document.getElementById("dwarf-save-form").addEventListener("submit", async () => {
      const name = document.getElementById("dwarf-rig-name-input").value.trim();
      if (!name) return;
      const updated = await postJson("/api/rig/save", { name });
      if (updated) applyStateSnapshot(updated);
    });

    document.getElementById("dwarf-rig-select").addEventListener("change", async (e) => {
      const idx = Number(e.target.value) || 0;
      const updated = await postJson("/api/rig/select", { index: idx });
      if (updated) applyStateSnapshot(updated);
    });
  }

  function applyStateSnapshot(snap) {
    applyingRemote = true;
    try {
      const pill = document.getElementById("dwarf-hmi-pill");
      const label = document.getElementById("dwarf-hmi-label");
      if (pill && label) {
        pill.dataset.online = snap.hmi_connected ? "true" : "false";
        label.textContent = snap.hmi_connected ? "DWARF LIVE" : "DWARF DAEMON";
      }

      const rigSelect = document.getElementById("dwarf-rig-select");
      if (rigSelect && Array.isArray(snap.rigs)) {
        rigSelect.innerHTML = "";
        snap.rigs.forEach((name, idx) => {
          const opt = document.createElement("option");
          opt.value = String(idx);
          opt.textContent = name;
          if (idx === snap.active_rig_index) opt.selected = true;
          rigSelect.appendChild(opt);
        });
      }

      if (snap.params) {
        const ui = window.__aidaxUI;
        if (ui) {
          Object.entries(KNOB_TO_ID).forEach(([key, paramId]) => {
            if (snap.params[paramId] !== undefined) {
              ui.setKnob(key, Number(snap.params[paramId]));
            }
          });
          ui.setFlags({
            globalBypass: snap.params[17] !== undefined ? snap.params[17] >= 0.5 : undefined,
            netBypass: snap.params[2] !== undefined ? snap.params[2] >= 0.5 : undefined,
            eqBypass: snap.params[3] !== undefined ? snap.params[3] >= 0.5 : undefined,
            cabBypass: snap.params[16] !== undefined ? snap.params[16] >= 0.5 : undefined,
            dcBlocker: snap.params[20] !== undefined ? snap.params[20] >= 0.5 : undefined,
            eqPos: snap.params[4] !== undefined ? (snap.params[4] >= 0.5 ? "PRE" : "POST") : undefined,
            mType: snap.params[10] !== undefined ? (snap.params[10] >= 0.5 ? "BP" : "PEAK") : undefined
          });
          if (snap.model_input_size !== undefined) {
            ui.setModelInputSize(Number(snap.model_input_size));
          }
          if (snap.meter_in_pct !== undefined || snap.meter_out_pct !== undefined) {
            ui.setLiveMeters(Number(snap.meter_in_pct || 0), Number(snap.meter_out_pct || 0), !!snap.meter_clip);
          }
        }

        const setStagePressed = (domId, bypassParamId) => {
          const el = document.getElementById(domId);
          if (el && snap.params[bypassParamId] !== undefined) {
            el.setAttribute("aria-pressed", Number(snap.params[bypassParamId]) < 0.5 ? "true" : "false");
          }
        };
        setStagePressed("node-gate", 24);
        setStagePressed("node-delay", 40);
        setStagePressed("node-reverb", 56);

        Object.entries(TRIM_TO_ID).forEach(([domId, paramId]) => {
          const el = document.getElementById(domId);
          if (el && snap.params[paramId] !== undefined) {
            el.value = String(snap.params[paramId]);
            el.dispatchEvent(new Event("input", { bubbles: true }));
          }
        });

        document.querySelectorAll("input.ft-slider[data-param-id]").forEach((el) => {
          const paramId = Number(el.dataset.paramId);
          if (snap.params[paramId] !== undefined) {
            el.value = String(snap.params[paramId]);
            if (ui && ui.formatFxReadout) ui.formatFxReadout(el);
          }
        });
      }

      // Sync MOD OS 1.15 RC2 CPU Monitor + Analog Inputs & Outputs readouts
      if (snap.system) {
        const sys = snap.system;
        const cpuBtn = document.getElementById("dwarf-cpu-btn");
        if (cpuBtn) cpuBtn.textContent = `CPU ${Number(sys.dsp_load_pct || 0).toFixed(1)}%`;
        const cpuSum = document.getElementById("dwarf-cpu-summary");
        if (cpuSum) {
          cpuSum.textContent = `${Number(sys.dsp_load_pct || 0).toFixed(1)}% / Peak ${Number(sys.dsp_peak_pct || 0).toFixed(1)}%`;
        }
        const cpuSys = document.getElementById("dwarf-cpu-sys");
        if (cpuSys) {
          cpuSys.textContent = `${Number(sys.temp_c || 0).toFixed(1)}°C · ${sys.mem_used_mb || 0}/${sys.mem_total_mb || 0} MB · ${sys.xruns || 0} XRUNs`;
        }
        const blocksEl = document.getElementById("dwarf-cpu-blocks");
        if (blocksEl && Array.isArray(sys.block_cpu)) {
          blocksEl.innerHTML = sys.block_cpu
            .map((b) => {
              const pct = Math.min(100, Math.max(0, Number(b.cpu_pct || 0)));
              const pk = Number(b.peak_pct || 0).toFixed(1);
              return `<div class="dwarf-metric-row">
                <span style="min-width:86px;color:${b.active ? "#dbd8ce" : "#7e7a70"}">${b.name}</span>
                <div class="dwarf-bar-track"><div class="dwarf-bar-fill" style="width:${pct}%"></div></div>
                <span style="min-width:92px;text-align:right">${pct.toFixed(1)}% / ${pk}%</span>
              </div>`;
            })
            .join("");
        }

        const inl = Number(sys.input_l_gain_db || 0);
        const inr = Number(sys.input_r_gain_db || 0);
        const inlMax = Number(sys.input_l_max_dbu ?? 12 - inl);
        const inrMax = Number(sys.input_r_max_dbu ?? 12 - inr);
        const inlVal = document.getElementById("dwarf-inl-val");
        if (inlVal) inlVal.textContent = `+${inl.toFixed(1)} dB (Max ${inlMax >= 0 ? "+" : ""}${inlMax.toFixed(1)} dBu)`;
        const inrVal = document.getElementById("dwarf-inr-val");
        if (inrVal) inrVal.textContent = `+${inr.toFixed(1)} dB (Max ${inrMax >= 0 ? "+" : ""}${inrMax.toFixed(1)} dBu)`;
        const inlSl = document.getElementById("dwarf-inl-slider");
        if (inlSl && document.activeElement !== inlSl) inlSl.value = String(inl);
        const inrSl = document.getElementById("dwarf-inr-slider");
        if (inrSl && document.activeElement !== inrSl) inrSl.value = String(inr);
        const inLvl = document.getElementById("dwarf-in-lvl");
        if (inLvl) inLvl.textContent = `${Number(sys.in_level_db ?? -96).toFixed(1)} dBFS (${snap.meter_in_pct || 0}%)`;
        const outLvl = document.getElementById("dwarf-out-lvl");
        if (outLvl) outLvl.textContent = `${Number(sys.out_level_db ?? -96).toFixed(1)} dBFS (${snap.meter_out_pct || 0}%)`;
        const outMax = document.getElementById("dwarf-out-max");
        if (outMax) outMax.textContent = `+${Number(sys.output_max_dbu ?? 12).toFixed(1)} dBu`;
        const hpVal = document.getElementById("dwarf-hp-val");
        if (hpVal) hpVal.textContent = `${sys.headphone_gain ?? 11} / 15`;
        const hpSl = document.getElementById("dwarf-hp-slider");
        if (hpSl && document.activeElement !== hpSl) hpSl.value = String(sys.headphone_gain ?? 11);
      }
    } finally {
      applyingRemote = false;
    }
  }

  function bindOutgoingControls() {
    // 1. Observe all AIDA-X rotary knobs via aria-valuenow mutations
    document.querySelectorAll(".amp-knob[data-knob]").forEach((el) => {
      const key = el.dataset.knob;
      const id = KNOB_TO_ID[key];
      if (id === undefined) return;
      const obs = new MutationObserver(() => {
        const v = parseFloat(el.getAttribute("aria-valuenow") || "0");
        sendParam(id, v);
      });
      obs.observe(el, { attributes: true, attributeFilter: ["aria-valuenow"] });
    });

    // 2. Switches & signal-chain stage toggles
    const bindToggle = (domId, paramId, readVal) => {
      const el = document.getElementById(domId);
      if (!el) return;
      el.addEventListener("click", () => {
        setTimeout(() => sendParam(paramId, readVal(el)), 0);
      });
    };

    bindToggle("sw-power-on", 17, (el) => (el.getAttribute("aria-checked") === "true" ? 0.0 : 1.0));
    bindToggle("sw-pre-post", 4, (el) => (el.getAttribute("aria-checked") === "true" ? 1.0 : 0.0));
    bindToggle("sw-peak-bp", 10, (el) => (el.getAttribute("aria-checked") === "true" ? 0.0 : 1.0));
    bindToggle("node-gate", 24, (el) => (el.getAttribute("aria-pressed") === "true" ? 0.0 : 1.0));
    bindToggle("node-neural-amp", 2, (el) => (el.getAttribute("aria-pressed") === "true" ? 0.0 : 1.0));
    bindToggle("node-tone-eq", 3, (el) => (el.getAttribute("aria-pressed") === "true" ? 0.0 : 1.0));
    bindToggle("ft-eq-toggle", 3, (el) => (el.getAttribute("aria-pressed") === "true" ? 0.0 : 1.0));
    bindToggle("node-cab-ir", 16, (el) => (el.getAttribute("aria-pressed") === "true" ? 0.0 : 1.0));
    bindToggle("node-delay", 40, (el) => (el.getAttribute("aria-pressed") === "true" ? 0.0 : 1.0));
    bindToggle("node-reverb", 56, (el) => (el.getAttribute("aria-pressed") === "true" ? 0.0 : 1.0));
    bindToggle("ft-dc-toggle", 20, (el) => (el.getAttribute("aria-pressed") === "true" ? 1.0 : 0.0));

    // 3. Fine-Tune & FX sliders (GATE 25..29, DELAY 42..48, REVERB 59..63)
    Object.entries(TRIM_TO_ID).forEach(([domId, paramId]) => {
      const el = document.getElementById(domId);
      if (!el) return;
      el.addEventListener("input", () => sendParam(paramId, Number(el.value)));
    });
    document.querySelectorAll("input.ft-slider[data-param-id]").forEach((el) => {
      const paramId = Number(el.dataset.paramId);
      el.addEventListener("input", () => sendParam(paramId, Number(el.value)));
    });

    // 4. Model & Cabinet IR file uploads directly to Dwarf <data-dir>
    const wireUpload = (domId, endpoint) => {
      const el = document.getElementById(domId);
      if (!el) return;
      el.addEventListener("change", async () => {
        const f = el.files && el.files[0];
        if (!f) return;
        const buf = await f.arrayBuffer();
        await fetch(`${endpoint}?name=${encodeURIComponent(f.name)}`, {
          method: "POST",
          headers: { "Content-Type": "application/octet-stream" },
          body: buf
        });
      });
    };
    wireUpload("model-file-input", "/api/upload/model");
    wireUpload("cab-file-input", "/api/upload/cabinet");
  }

  async function init() {
    mountDwarfControls();
    bindOutgoingControls();

    try {
      const res = await fetch("/api/state");
      if (res.ok) applyStateSnapshot(await res.json());
    } catch (_) {}

    if (typeof EventSource !== "undefined") {
      const es = new EventSource("/api/events");
      es.onmessage = (ev) => {
        try {
          const data = JSON.parse(ev.data);
          if (data.type === "state") applyStateSnapshot(data);
        } catch (_) {}
      };
    }
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
