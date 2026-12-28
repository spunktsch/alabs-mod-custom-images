mod audio;
mod engine;
mod hmi;
mod protocol;
mod rig;
mod system;
mod web;

use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use aidadx_core::pipeline::{DrumRuntimeConfig, GateState, LogLevel, StepPattern};

use crate::audio::RunningAudio;
use crate::engine::DwarfEngineHandle;
use crate::hmi::HmiTransport;
use crate::protocol::{
    bypass_param_id, fmt_meters, fmt_model_input_size, fmt_model_name, fmt_rig, fmt_sync_param,
    fmt_tuner, parse_hmi_frame, tuner_active_id, tuner_mute_id, HmiEvent,
};
use crate::rig::{RigPreset, RigStore};
use crate::system::SystemMonitor;
use crate::web::{
    spawn_http_server, WebAction, WebDrumTelemetry, WebGateTelemetry, WebStateSnapshot,
    WebTunerTelemetry,
};

/// MOD Dwarf's Buildroot libc-2.27.so was built without exporting `getrandom@@GLIBC_2.25`,
/// even though the Dwarf kernel (6.1.15-rt7) supports `SYS_getrandom`.
/// Linking with `-Wl,--wrap=getrandom` routes all `getrandom` calls (including from Rust `std`)
/// directly through `syscall(SYS_getrandom, ...)` so the binary has zero dependency on
/// `getrandom@GLIBC_2.25`.
#[cfg(target_os = "linux")]
#[no_mangle]
pub unsafe extern "C" fn __wrap_getrandom(
    buf: *mut libc::c_void,
    buflen: libc::size_t,
    flags: libc::c_uint,
) -> libc::ssize_t {
    libc::syscall(libc::SYS_getrandom, buf, buflen, flags) as libc::ssize_t
}

struct Config {
    hmi_addr: Option<String>,
    hmi_baud: u32,
    http_addr: Option<String>,
    webui_dir: PathBuf,
    data_dir: PathBuf,
    dummy_audio: bool,
    sample_rate: f64,
    buffer_size: usize,
    swapped_channels: bool,
    run_seconds: Option<u64>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hmi_addr: None,
            hmi_baud: crate::hmi::DEFAULT_HMI_BAUD,
            http_addr: None,
            webui_dir: PathBuf::from("../../AIDA-X/docs/ui-preview"),
            data_dir: PathBuf::from("./aidax-data"),
            dummy_audio: cfg!(not(feature = "jack")),
            sample_rate: 48_000.0,
            buffer_size: 128,
            swapped_channels: false,
            run_seconds: None,
        }
    }
}

fn parse_args() -> Result<Config, String> {
    let mut cfg = Config::default();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--hmi-addr" => {
                let val = args.next().ok_or("--hmi-addr requires a value")?;
                cfg.hmi_addr = if val == "none" { None } else { Some(val) };
            }
            "--hmi-baud" => {
                let val = args.next().ok_or("--hmi-baud requires a baud rate")?;
                cfg.hmi_baud = val
                    .parse::<u32>()
                    .map_err(|_| format!("invalid --hmi-baud '{val}'"))?;
            }
            "--http-addr" => {
                let val = args.next().ok_or("--http-addr requires host:port")?;
                cfg.http_addr = if val == "none" { None } else { Some(val) };
            }
            "--webui-dir" => {
                let val = args.next().ok_or("--webui-dir requires a path")?;
                cfg.webui_dir = PathBuf::from(val);
            }
            "--data-dir" => {
                let val = args.next().ok_or("--data-dir requires a path")?;
                cfg.data_dir = PathBuf::from(val);
            }
            "--dummy-audio" => cfg.dummy_audio = true,
            "--swapped-channels" => cfg.swapped_channels = true,
            "--sample-rate" => {
                let val = args.next().ok_or("--sample-rate requires Hz")?;
                cfg.sample_rate = val
                    .parse::<f64>()
                    .map_err(|_| format!("invalid --sample-rate '{val}'"))?;
            }
            "--buffer-size" => {
                let val = args.next().ok_or("--buffer-size requires frames")?;
                cfg.buffer_size = val
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --buffer-size '{val}'"))?;
            }
            "--run-seconds" => {
                let val = args.next().ok_or("--run-seconds requires integer seconds")?;
                cfg.run_seconds = Some(
                    val.parse::<u64>()
                        .map_err(|_| format!("invalid --run-seconds '{val}'"))?,
                );
            }
            "--help" | "-h" => {
                println!(
                    "aidadx-dwarf-daemon\n\
                     \n\
                     OPTIONS:\n\
                       --hmi-addr <ADDR>      tcp://127.0.0.1:9900, /dev/ttyS3, or none\n\
                       --hmi-baud <RATE>      Serial baud rate for HMI UART (default: 1500000)\n\
                       --http-addr <ADDR>     0.0.0.0:8080 or none (Companion Web UI)\n\
                       --webui-dir <PATH>     Path to AIDA-X Web UI assets\n\
                       --data-dir <PATH>      Directory for rigs/, models/, irs/\n\
                       --dummy-audio          Run paced dummy audio engine (no JACK required)\n\
                       --sample-rate <HZ>     Sample rate for dummy audio (default: 48000)\n\
                       --buffer-size <FRAMES> Buffer size for dummy audio (default: 128)\n\
                       --swapped-channels     Swap L/R audio channels (MOD Dwarf hardware)\n\
                       --run-seconds <SECS>   Exit cleanly after N seconds"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    Ok(cfg)
}

fn sync_rig_to_hmi(
    transport: &mut HmiTransport,
    rig_idx: usize,
    rig: &RigPreset,
    model_input_size: u32,
) -> Result<(), String> {
    transport.send_command(&fmt_rig(rig_idx + 1, &rig.name))?;
    transport.send_command(&fmt_model_name(&rig.model))?;
    transport.send_command(&fmt_model_input_size(model_input_size))?;
    for (&id, &val) in &rig.params {
        transport.send_command(&fmt_sync_param(id, val))?;
    }
    Ok(())
}

fn midi_note_name(midi: i32) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let pc = midi.rem_euclid(12) as usize;
    let octave = midi.div_euclid(12) - 1;
    format!("{}{}", NAMES[pc], octave)
}

fn slugify(name: &str) -> String {
    let s: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = s.trim_matches('-');
    if trimmed.is_empty() {
        "custom-rig".to_string()
    } else {
        trimmed.to_string()
    }
}

fn refresh_shared_state(
    shared: &Arc<Mutex<WebStateSnapshot>>,
    store: &RigStore,
    rig_paths: &[PathBuf],
    rig_idx: usize,
    active_rig: &RigPreset,
    model_input_size: u32,
    hmi_connected: bool,
    meters: (u8, u8, bool),
) {
    let rig_names: Vec<String> = rig_paths
        .iter()
        .map(|p| {
            store
                .load_rig(p)
                .map(|r| r.name)
                .unwrap_or_else(|_| p.file_stem().unwrap_or_default().to_string_lossy().into_owned())
        })
        .collect();
    let models = store
        .list_models()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    let cabinets = store
        .list_irs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();

    let active_model_label = if active_rig.model.eq_ignore_ascii_case("default")
        || active_rig.model.trim().is_empty()
    {
        "default".to_string()
    } else {
        std::path::Path::new(&active_rig.model)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| active_rig.model.clone())
    };

    let mut guard = shared.lock().unwrap();
    guard.active_rig_index = rig_idx;
    guard.active_rig_name = active_rig.name.clone();
    guard.rigs = rig_names;
    guard.active_model = active_model_label;
    guard.models = models;
    guard.cabinets = cabinets;
    guard.params = active_rig.params.clone();
    guard.model_input_size = model_input_size;
    guard.hmi_connected = hmi_connected;
    guard.meter_in_pct = meters.0;
    guard.meter_out_pct = meters.1;
    guard.meter_clip = meters.2;
    guard.version = guard.version.wrapping_add(1);
}

fn main() {
    // Keep main control, HTTP/SSE, HMI UART, and FileLoader threads on Cortex-A35 cores 0..=2
    // so core 3 remains exclusively reserved for the real-time JACK audio callback.
    #[cfg(target_os = "linux")]
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::CPU_ZERO(&mut set);
        for cpu in 0..=2 {
            libc::CPU_SET(cpu, &mut set);
        }
        let _ = libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set);
    }

    let cfg = match parse_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[aidadx-daemon] {e}");
            std::process::exit(2);
        }
    };

    let store = RigStore::open(&cfg.data_dir).unwrap_or_else(|e| {
        eprintln!("[aidadx-daemon] {e}");
        std::process::exit(1);
    });
    let mut rig_paths = store.list_rigs().unwrap_or_default();
    let mut rig_idx: usize = 0;
    let mut active_rig = rig_paths
        .get(rig_idx)
        .and_then(|p| store.load_rig(p).ok())
        .unwrap_or_else(RigPreset::factory_default);

    let logger = Arc::new(|level: LogLevel, msg: &str| {
        let tag = match level {
            LogLevel::Info => "INFO",
            LogLevel::Error => "ERR",
        };
        eprintln!("[aidadx-loader:{tag}] {msg}");
    });

    let (mut engine_handle, audio_proc) = DwarfEngineHandle::create(
        cfg.sample_rate,
        cfg.buffer_size,
        cfg.swapped_channels,
        Some(logger),
    );
    engine_handle.apply_rig(&active_rig);

    let (running_audio, actual_sr, actual_bs) = if cfg.dummy_audio {
        eprintln!(
            "[aidadx-daemon] started dummy audio ({} Hz, {} frames, rig='{}')",
            cfg.sample_rate, cfg.buffer_size, active_rig.name
        );
        (
            RunningAudio::start_dummy(audio_proc, cfg.sample_rate, cfg.buffer_size),
            cfg.sample_rate as u32,
            cfg.buffer_size as u32,
        )
    } else {
        #[cfg(feature = "jack")]
        {
            match RunningAudio::start_jack(audio_proc, "aidadx") {
                Ok((running, sr, bs)) => {
                    eprintln!(
                        "[aidadx-daemon] started JACK client 'aidadx' ({sr} Hz, {bs} frames, rig='{}')",
                        active_rig.name
                    );
                    (running, sr as u32, bs as u32)
                }
                Err(e) => {
                    eprintln!("[aidadx-daemon] {e}");
                    std::process::exit(1);
                }
            }
        }
        #[cfg(not(feature = "jack"))]
        {
            eprintln!("[aidadx-daemon] built without --features jack; pass --dummy-audio");
            std::process::exit(1);
        }
    };

    let mut hmi = cfg.hmi_addr.as_deref().map(|addr| {
        let mut transport = HmiTransport::connect(addr, cfg.hmi_baud).unwrap_or_else(|e| {
            eprintln!("[aidadx-daemon] {e}");
            std::process::exit(1);
        });
        transport.send_boot(4).unwrap_or_else(|e| {
            eprintln!("[aidadx-daemon] {e}");
            std::process::exit(1);
        });
        let _ = sync_rig_to_hmi(
            &mut transport,
            rig_idx,
            &active_rig,
            engine_handle.model_input_size(),
        );
        eprintln!(
            "[aidadx-daemon] connected to HMI at '{addr}' and synced rig '{}'",
            active_rig.name
        );
        transport
    });

    let mut sys_monitor = SystemMonitor::new();
    let shared_web_state = Arc::new(Mutex::new(WebStateSnapshot::default()));
    {
        let mut guard = shared_web_state.lock().unwrap();
        let p = engine_handle.params();
        let active_blocks = [
            !p.bypass && !p.gate.bypass,
            !p.bypass && !p.net_bypass,
            !p.bypass && !p.eq_bypass,
            !p.bypass && !p.cabsim_bypass,
            !p.bypass && !p.delay.bypass,
            !p.bypass && !p.reverb.bypass,
            false,
        ];
        guard.system = sys_monitor.sample(
            running_audio.dsp_load_pct(),
            running_audio.xruns(),
            actual_sr,
            actual_bs,
            active_blocks,
            -96.0,
            -96.0,
        );
    }
    refresh_shared_state(
        &shared_web_state,
        &store,
        &rig_paths,
        rig_idx,
        &active_rig,
        engine_handle.model_input_size(),
        hmi.is_some(),
        (0, 0, false),
    );

    let (web_tx, web_rx) = mpsc::channel::<WebAction>();
    if let Some(bind_addr) = cfg.http_addr.as_deref() {
        spawn_http_server(bind_addr, cfg.webui_dir.clone(), shared_web_state.clone(), web_tx)
            .unwrap_or_else(|e| {
                eprintln!("[aidadx-daemon] {e}");
                std::process::exit(1);
            });
    }

    let started = Instant::now();
    let mut last_telemetry = Instant::now();
    let mut last_sys_poll = Instant::now();
    let mut last_model_size = engine_handle.model_input_size();
    let mut last_meter_state: (u8, u8, bool) = (0, 0, false);
    let mut last_tuner_frame = String::new();

    loop {
        if let Some(limit) = cfg.run_seconds {
            if started.elapsed() >= Duration::from_secs(limit) {
                break;
            }
        }

        // 1. Drain actions from the Companion Web UI HTTP server
        while let Ok(action) = web_rx.try_recv() {
            match action {
                WebAction::SetParam { id, value } => {
                    if engine_handle.set_parameter(id, value) {
                        active_rig.params.insert(id, value);
                        if let Some(t) = hmi.as_mut() {
                            let _ = t.send_command(&fmt_sync_param(id, value));
                        }
                        refresh_shared_state(
                            &shared_web_state,
                            &store,
                            &rig_paths,
                            rig_idx,
                            &active_rig,
                            last_model_size,
                            hmi.is_some(),
                            last_meter_state,
                        );
                        eprintln!("[aidadx-web<-] param id={id} val={value:.2}");
                    }
                }
                WebAction::SelectRig { index } => {
                    if let Some(path) = rig_paths.get(index) {
                        if let Ok(next_rig) = store.load_rig(path) {
                            rig_idx = index;
                            active_rig = next_rig;
                            engine_handle.apply_rig(&active_rig);
                            if let Some(t) = hmi.as_mut() {
                                let _ = sync_rig_to_hmi(t, rig_idx, &active_rig, last_model_size);
                            }
                            refresh_shared_state(
                                &shared_web_state,
                                &store,
                                &rig_paths,
                                rig_idx,
                                &active_rig,
                                last_model_size,
                                hmi.is_some(),
                                last_meter_state,
                            );
                        }
                    }
                }
                WebAction::SaveRig { name } => {
                    active_rig.name = name.clone();
                    let slug = format!("{:02}-{}", rig_paths.len() + 1, slugify(&name));
                    if store.save_rig(&slug, &active_rig).is_ok() {
                        rig_paths = store.list_rigs().unwrap_or_default();
                        rig_idx = rig_paths
                            .iter()
                            .position(|p| p.file_stem().and_then(|s| s.to_str()) == Some(slug.as_str()))
                            .unwrap_or(0);
                        if let Some(t) = hmi.as_mut() {
                            let _ = t.send_command(&fmt_rig(rig_idx + 1, &active_rig.name));
                        }
                        refresh_shared_state(
                            &shared_web_state,
                            &store,
                            &rig_paths,
                            rig_idx,
                            &active_rig,
                            last_model_size,
                            hmi.is_some(),
                            last_meter_state,
                        );
                        eprintln!("[aidadx-web<-] saved rig '{name}'");
                    }
                }
                WebAction::ImportRig {
                    name,
                    slug,
                    activate,
                    params,
                    model_filename,
                    model_bytes,
                    cabinet_filename,
                    cabinet_bytes,
                } => {
                    let mut imported = active_rig.clone();
                    imported.name = name.clone();
                    imported.params = params;

                    if let (Some(fname), Some(bytes)) = (model_filename, model_bytes) {
                        let safe = std::path::Path::new(&fname)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("imported.aidax");
                        let dst = store.models_dir().join(safe);
                        let unchanged = fs::read(&dst).map(|old| old == bytes).unwrap_or(false);
                        if unchanged || fs::write(&dst, &bytes).is_ok() {
                            imported.model = dst.to_string_lossy().into_owned();
                        }
                    }
                    if let (Some(fname), Some(bytes)) = (cabinet_filename, cabinet_bytes) {
                        let safe = std::path::Path::new(&fname)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("imported_48k.wav");
                        let dst = store.irs_dir().join(safe);
                        let unchanged = fs::read(&dst).map(|old| old == bytes).unwrap_or(false);
                        if unchanged || fs::write(&dst, &bytes).is_ok() {
                            imported.cabinet = dst.to_string_lossy().into_owned();
                        }
                    }

                    let file_slug = if slug.is_empty() {
                        slugify(&name)
                    } else {
                        slugify(&slug)
                    };
                    if store.save_rig(&file_slug, &imported).is_ok() {
                        rig_paths = store.list_rigs().unwrap_or_default();
                        if activate {
                            rig_idx = rig_paths
                                .iter()
                                .position(|p| {
                                    p.file_stem().and_then(|s| s.to_str()) == Some(file_slug.as_str())
                                })
                                .unwrap_or(rig_idx);
                            active_rig = imported;
                            engine_handle.apply_rig(&active_rig);
                            if let Some(t) = hmi.as_mut() {
                                let _ = sync_rig_to_hmi(t, rig_idx, &active_rig, last_model_size);
                            }
                        }
                        refresh_shared_state(
                            &shared_web_state,
                            &store,
                            &rig_paths,
                            rig_idx,
                            &active_rig,
                            last_model_size,
                            hmi.is_some(),
                            last_meter_state,
                        );
                        eprintln!(
                            "[aidadx-web<-] imported rig '{name}' (slug={file_slug}, activate={activate})"
                        );
                    }
                }
                WebAction::UploadModel { filename, bytes } => {
                    let dst = store.models_dir().join(&filename);
                    if fs::write(&dst, &bytes).is_ok() {
                        active_rig.model = dst.to_string_lossy().into_owned();
                        engine_handle.load_model_path(dst);
                        if let Some(t) = hmi.as_mut() {
                            let _ = t.send_command(&fmt_model_name(&filename));
                        }
                        refresh_shared_state(
                            &shared_web_state,
                            &store,
                            &rig_paths,
                            rig_idx,
                            &active_rig,
                            last_model_size,
                            hmi.is_some(),
                            last_meter_state,
                        );
                        eprintln!("[aidadx-web<-] uploaded model '{filename}' ({} bytes)", bytes.len());
                    }
                }
                WebAction::UploadCabinet { filename, bytes } => {
                    let dst = store.irs_dir().join(&filename);
                    if fs::write(&dst, &bytes).is_ok() {
                        active_rig.cabinet = dst.to_string_lossy().into_owned();
                        engine_handle.load_cabinet_path(dst);
                        refresh_shared_state(
                            &shared_web_state,
                            &store,
                            &rig_paths,
                            rig_idx,
                            &active_rig,
                            last_model_size,
                            hmi.is_some(),
                            last_meter_state,
                        );
                        eprintln!("[aidadx-web<-] uploaded cabinet IR '{filename}' ({} bytes)", bytes.len());
                    }
                }
                WebAction::DrumAudition { pad, velocity } => {
                    engine_handle.audition_drum_pad(pad, velocity);
                }
                WebAction::SetDrumPattern { json } => {
                    match StepPattern::from_compact_json(&json) {
                        Ok(pattern) => {
                            engine_handle.set_drum_pattern(pattern);
                        }
                        Err(e) => {
                            eprintln!("[aidadx-web<-] invalid drum pattern JSON: {e}");
                        }
                    }
                }
                WebAction::SetDrumConfig { json } => {
                    match serde_json::from_str::<DrumRuntimeConfig>(&json) {
                        Ok(config) => {
                            engine_handle.set_drum_config(config);
                        }
                        Err(e) => {
                            eprintln!("[aidadx-web<-] invalid drum config JSON: {e}");
                        }
                    }
                }
                WebAction::UploadDrumMidi { filename, bytes } => {
                    match engine_handle.load_drum_midi_bytes(&bytes) {
                        Ok(()) => {
                            eprintln!(
                                "[aidadx-web<-] loaded drum MIDI '{filename}' ({} bytes)",
                                bytes.len()
                            );
                        }
                        Err(e) => {
                            eprintln!("[aidadx-web<-] failed to load drum MIDI '{filename}': {e}");
                        }
                    }
                }
                WebAction::ResetXruns => {
                    running_audio.reset_xruns();
                    let mut guard = shared_web_state.lock().unwrap();
                    guard.system.xruns = 0;
                    guard.version = guard.version.wrapping_add(1);
                }
                WebAction::ResetCpuPeak => {
                    sys_monitor.reset_cpu_peak();
                    let mut guard = shared_web_state.lock().unwrap();
                    guard.system.dsp_peak_pct = 0.0;
                    for b in &mut guard.system.block_cpu {
                        b.peak_pct = 0.0;
                    }
                    guard.version = guard.version.wrapping_add(1);
                }
                WebAction::SetAudioGain { control, value } => {
                    if let Err(e) = sys_monitor.set_audio_gain(&control, value) {
                        eprintln!("[aidadx-web<-] audio gain error ({control}={value}): {e}");
                    } else {
                        let mut guard = shared_web_state.lock().unwrap();
                        guard.system.headphone_gain = sys_monitor.headphone_gain;
                        guard.system.input_l_stage = sys_monitor.input_l_stage;
                        guard.system.input_r_stage = sys_monitor.input_r_stage;
                        guard.system.input_l_gain_db = sys_monitor.input_l_gain_db;
                        guard.system.input_r_gain_db = sys_monitor.input_r_gain_db;
                        guard.system.input_l_max_dbu = 12.0 - sys_monitor.input_l_gain_db;
                        guard.system.input_r_max_dbu = 12.0 - sys_monitor.input_r_gain_db;
                        guard.version = guard.version.wrapping_add(1);
                        eprintln!("[aidadx-web<-] audio gain {control}={value}");
                    }
                }
                WebAction::SetInputGainDb { channel, gain_db } => {
                    if let Err(e) = sys_monitor.set_input_gain_db(&channel, gain_db) {
                        eprintln!("[aidadx-web<-] input gain error ({channel}={gain_db}): {e}");
                    } else {
                        let mut guard = shared_web_state.lock().unwrap();
                        guard.system.input_l_stage = sys_monitor.input_l_stage;
                        guard.system.input_r_stage = sys_monitor.input_r_stage;
                        guard.system.input_l_gain_db = sys_monitor.input_l_gain_db;
                        guard.system.input_r_gain_db = sys_monitor.input_r_gain_db;
                        guard.system.input_l_max_dbu = 12.0 - sys_monitor.input_l_gain_db;
                        guard.system.input_r_max_dbu = 12.0 - sys_monitor.input_r_gain_db;
                        guard.version = guard.version.wrapping_add(1);
                        eprintln!(
                            "[aidadx-web<-] input gain {channel}={:.1} dB (max {:.1} dBu)",
                            if channel == "right" || channel == "input_r" {
                                sys_monitor.input_r_gain_db
                            } else {
                                sys_monitor.input_l_gain_db
                            },
                            12.0 - if channel == "right" || channel == "input_r" {
                                sys_monitor.input_r_gain_db
                            } else {
                                sys_monitor.input_l_gain_db
                            }
                        );
                    }
                }
                WebAction::Reboot => {
                    eprintln!("[aidadx-web<-] rebooting MOD Dwarf via /api/system/reboot");
                    #[cfg(unix)]
                    unsafe {
                        libc::sync();
                    }
                    let _ = std::process::Command::new("reboot").spawn();
                }
                WebAction::EnterUpdateMode => {
                    eprintln!("[aidadx-web<-] entering MOD Dwarf update/restore mode (sync + CMD_RESTORE)");
                    #[cfg(unix)]
                    unsafe {
                        libc::sync();
                    }
                    if let Some(t) = hmi.as_mut() {
                        if let Err(e) = t.send_restore() {
                            eprintln!("[aidadx-daemon] failed to send CMD_RESTORE to HMI: {e}");
                        }
                    } else {
                        eprintln!("[aidadx-daemon] warning: EnterUpdateMode requested without HMI connection");
                    }
                }
            }
        }

        // 2. Poll events from the physical MOD Dwarf HMI controller
        if let Some(transport) = hmi.as_mut() {
            match transport.poll_frames() {
                Ok(frames) => {
                    let mut state_dirty = false;
                    for frame in frames {
                        match parse_hmi_frame(&frame) {
                            HmiEvent::Ack => {
                                eprintln!("[aidadx-hmi<-] ack ({frame})");
                            }
                            HmiEvent::Param { id, value } => {
                                let ok = engine_handle.set_parameter(id, value);
                                if ok {
                                    active_rig.params.insert(id, value);
                                    state_dirty = true;
                                }
                                eprintln!("[aidadx-hmi<-] param id={id} val={value:.2} applied={ok}");
                            }
                            HmiEvent::Bypass { block, enabled } => {
                                if let Some(byp_id) = bypass_param_id(block) {
                                    let byp_val = if enabled { 0.0 } else { 1.0 };
                                    let ok = engine_handle.set_parameter(byp_id, byp_val);
                                    if ok {
                                        active_rig.params.insert(byp_id, byp_val);
                                        state_dirty = true;
                                    }
                                    eprintln!(
                                        "[aidadx-hmi<-] block={block} enabled={enabled} -> param {byp_id}={byp_val} applied={ok}"
                                    );
                                }
                            }
                            HmiEvent::Tuner { active, mute } => {
                                let _ = engine_handle.set_parameter(
                                    tuner_active_id(),
                                    if active { 1.0 } else { 0.0 },
                                );
                                let _ = engine_handle.set_parameter(
                                    tuner_mute_id(),
                                    if mute { 1.0 } else { 0.0 },
                                );
                                eprintln!("[aidadx-hmi<-] tuner active={active} mute={mute}");
                            }
                            HmiEvent::RigStep(delta) => {
                                if !rig_paths.is_empty() {
                                    let len = rig_paths.len() as isize;
                                    rig_idx = ((rig_idx as isize + delta as isize).rem_euclid(len))
                                        as usize;
                                    if let Ok(next_rig) = store.load_rig(&rig_paths[rig_idx]) {
                                        active_rig = next_rig;
                                        engine_handle.apply_rig(&active_rig);
                                        let _ = sync_rig_to_hmi(
                                            transport,
                                            rig_idx,
                                            &active_rig,
                                            engine_handle.model_input_size(),
                                        );
                                        state_dirty = true;
                                        eprintln!(
                                            "[aidadx-hmi<-] switched rig to [{}] '{}'",
                                            rig_idx + 1,
                                            active_rig.name
                                        );
                                    }
                                }
                            }
                            HmiEvent::ModelStep(delta) => {
                                let mut entries: Vec<Option<PathBuf>> = vec![None];
                                for p in store.list_models().unwrap_or_default() {
                                    entries.push(Some(p));
                                }
                                let cur_idx = if active_rig.model.eq_ignore_ascii_case("default")
                                    || active_rig.model.trim().is_empty()
                                {
                                    0usize
                                } else {
                                    entries
                                        .iter()
                                        .position(|e| {
                                            e.as_ref()
                                                .map(|p| p.to_string_lossy() == active_rig.model.as_str())
                                                .unwrap_or(false)
                                        })
                                        .unwrap_or(0)
                                };
                                let len = entries.len() as isize;
                                let next_idx = ((cur_idx as isize + delta as isize)
                                    .rem_euclid(len)) as usize;
                                match &entries[next_idx] {
                                    None => {
                                        active_rig.model = "default".to_string();
                                        engine_handle.load_default_model();
                                    }
                                    Some(path) => {
                                        active_rig.model = path.to_string_lossy().into_owned();
                                        engine_handle.load_model_path(path.clone());
                                    }
                                }
                                let _ = transport.send_command(&fmt_model_name(&active_rig.model));
                                state_dirty = true;
                                eprintln!(
                                    "[aidadx-hmi<-] switched amp model to '{}'",
                                    active_rig.model
                                );
                            }
                            HmiEvent::Unknown(raw) => {
                                eprintln!("[aidadx-hmi<-] {raw}");
                            }
                        }
                    }
                    if state_dirty {
                        refresh_shared_state(
                            &shared_web_state,
                            &store,
                            &rig_paths,
                            rig_idx,
                            &active_rig,
                            last_model_size,
                            true,
                            last_meter_state,
                        );
                    }
                }
                Err(e) => {
                    eprintln!("[aidadx-daemon] HMI error: {e}");
                    running_audio.stop();
                    std::process::exit(1);
                }
            }
        } else {
            thread::sleep(Duration::from_millis(25));
        }

        // 3. Rate-limited telemetry (~20 Hz, send only on change)
        if last_telemetry.elapsed() >= Duration::from_millis(50) {
            last_telemetry = Instant::now();
            engine_handle.collect_drum_garbage();

            let ms = engine_handle.model_input_size();
            if ms != last_model_size {
                last_model_size = ms;
                if let Some(t) = hmi.as_mut() {
                    let _ = t.send_command(&fmt_model_input_size(ms));
                }
                refresh_shared_state(
                    &shared_web_state,
                    &store,
                    &rig_paths,
                    rig_idx,
                    &active_rig,
                    last_model_size,
                    hmi.is_some(),
                    last_meter_state,
                );
            }

            let mut web_telemetry_dirty = false;

            let (in_peak, out_peak) = engine_handle.take_meters();
            let (mtr_cmd, mtr_state) = fmt_meters(in_peak, out_peak);
            if mtr_state != last_meter_state {
                last_meter_state = mtr_state;
                web_telemetry_dirty = true;
                if let Some(t) = hmi.as_mut() {
                    let _ = t.send_command(&mtr_cmd);
                }
            }

            let gate_snap = engine_handle.gate_telemetry();
            let web_gate = WebGateTelemetry {
                gain_reduction_db: gate_snap.gain_reduction_db,
                key_level_db: gate_snap.key_level_db,
                state: match gate_snap.state {
                    GateState::Closed => 0,
                    GateState::HoldRelease => 1,
                    GateState::Open => 2,
                },
            };

            let tuner_snap = engine_handle.poll_tuner();
            let web_tuner = WebTunerTelemetry {
                freq_hz: tuner_snap.freq_hz,
                cents: tuner_snap.cents,
                clarity: tuner_snap.clarity,
                midi_note: tuner_snap.midi_note,
                locked: tuner_snap.locked,
            };

            if engine_handle.params().tuner.active {
                let note = if tuner_snap.locked {
                    midi_note_name(tuner_snap.midi_note)
                } else {
                    "--".to_string()
                };
                let cents = tuner_snap.cents.round().clamp(-50.0, 50.0) as i8;
                let ref_hz = engine_handle.params().tuner.ref_a4.round() as u16;
                let tun_cmd = fmt_tuner(&note, cents, ref_hz);
                if tun_cmd != last_tuner_frame {
                    last_tuner_frame = tun_cmd.clone();
                    if let Some(t) = hmi.as_mut() {
                        let _ = t.send_command(&tun_cmd);
                    }
                }
            }

            let drum_snap = engine_handle.drum_telemetry();
            let web_drums = WebDrumTelemetry {
                playing: drum_snap.playing,
                current_step: drum_snap.current_step,
                current_bar: drum_snap.current_bar,
                beat_pulse_counter: drum_snap.beat_pulse_counter,
                count_in_remaining: drum_snap.count_in_remaining,
                active_voices: drum_snap.active_voices,
                pad_hit_mask: drum_snap.pad_hit_mask,
            };

            {
                let mut guard = shared_web_state.lock().unwrap();
                let mut sys_dirty = false;
                if last_sys_poll.elapsed() >= Duration::from_secs(1) {
                    last_sys_poll = Instant::now();
                    let p = engine_handle.params();
                    let active_blocks = [
                        !p.bypass && !p.gate.bypass,
                        !p.bypass && !p.net_bypass,
                        !p.bypass && !p.eq_bypass,
                        !p.bypass && !p.cabsim_bypass,
                        !p.bypass && !p.delay.bypass,
                        !p.bypass && !p.reverb.bypass,
                        web_drums.playing,
                    ];
                    let peak_to_db = |v: f32| -> f32 {
                        if !v.is_finite() || v <= 1e-5 {
                            -96.0
                        } else {
                            (20.0 * v.log10()).clamp(-96.0, 0.0)
                        }
                    };
                    let next_sys = sys_monitor.sample(
                        running_audio.dsp_load_pct(),
                        running_audio.xruns(),
                        actual_sr,
                        actual_bs,
                        active_blocks,
                        peak_to_db(in_peak),
                        peak_to_db(out_peak),
                    );
                    if guard.system != next_sys {
                        guard.system = next_sys;
                        sys_dirty = true;
                    }
                }
                if web_telemetry_dirty
                    || sys_dirty
                    || guard.gate != web_gate
                    || guard.tuner != web_tuner
                    || guard.drums != web_drums
                {
                    guard.meter_in_pct = last_meter_state.0;
                    guard.meter_out_pct = last_meter_state.1;
                    guard.meter_clip = last_meter_state.2;
                    guard.gate = web_gate;
                    guard.tuner = web_tuner;
                    guard.drums = web_drums;
                    guard.version = guard.version.wrapping_add(1);
                }
            }
        }
    }

    eprintln!("[aidadx-daemon] shutting down cleanly");
    running_audio.stop();
}
