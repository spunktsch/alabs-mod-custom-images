mod audio;
mod engine;
mod hmi;
mod protocol;
mod rig;

use std::env;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use aidadx_core::pipeline::LogLevel;

use crate::audio::RunningAudio;
use crate::engine::DwarfEngineHandle;
use crate::hmi::HmiTransport;
use crate::protocol::{
    bypass_param_id, fmt_meters, fmt_model_input_size, fmt_rig, fmt_sync_param, fmt_tuner,
    parse_hmi_frame, tuner_active_id, tuner_mute_id, HmiEvent,
};
use crate::rig::{RigPreset, RigStore};

struct Config {
    hmi_addr: Option<String>,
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

fn main() {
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
    let rig_paths = store.list_rigs().unwrap_or_default();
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

    let running_audio = if cfg.dummy_audio {
        eprintln!(
            "[aidadx-daemon] started dummy audio ({} Hz, {} frames, rig='{}')",
            cfg.sample_rate, cfg.buffer_size, active_rig.name
        );
        RunningAudio::start_dummy(audio_proc, cfg.sample_rate, cfg.buffer_size)
    } else {
        #[cfg(feature = "jack")]
        {
            match RunningAudio::start_jack(audio_proc, "aidadx") {
                Ok((running, sr, bs)) => {
                    eprintln!(
                        "[aidadx-daemon] started JACK client 'aidadx' ({sr} Hz, {bs} frames, rig='{}')",
                        active_rig.name
                    );
                    running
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
        let mut transport = HmiTransport::connect(addr).unwrap_or_else(|e| {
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
        eprintln!("[aidadx-daemon] connected to HMI at '{addr}' and synced rig '{}'", active_rig.name);
        transport
    });

    let started = Instant::now();
    let mut last_telemetry = Instant::now();
    let mut last_model_size = engine_handle.model_input_size();
    let mut last_meter_state: (u8, u8, bool) = (0, 0, false);
    let mut last_tuner_frame = String::new();

    loop {
        if let Some(limit) = cfg.run_seconds {
            if started.elapsed() >= Duration::from_secs(limit) {
                break;
            }
        }

        if let Some(transport) = hmi.as_mut() {
            match transport.poll_frames() {
                Ok(frames) => {
                    for frame in frames {
                        match parse_hmi_frame(&frame) {
                            HmiEvent::Ack => {
                                eprintln!("[aidadx-hmi<-] ack ({frame})");
                            }
                            HmiEvent::Param { id, value } => {
                                let ok = engine_handle.set_parameter(id, value);
                                eprintln!("[aidadx-hmi<-] param id={id} val={value:.2} applied={ok}");
                            }
                            HmiEvent::Bypass { block, enabled } => {
                                if let Some(byp_id) = bypass_param_id(block) {
                                    // Canonical bypass params: 0.0 = active, 1.0 = bypassed
                                    let byp_val = if enabled { 0.0 } else { 1.0 };
                                    let ok = engine_handle.set_parameter(byp_id, byp_val);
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
                                        eprintln!(
                                            "[aidadx-hmi<-] switched rig to [{}] '{}'",
                                            rig_idx + 1,
                                            active_rig.name
                                        );
                                    }
                                }
                            }
                            HmiEvent::Unknown(raw) => {
                                eprintln!("[aidadx-hmi<-] {raw}");
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("[aidadx-daemon] HMI error: {e}");
                    break;
                }
            }

            // Rate-limited telemetry (~12 Hz, send only on change)
            if last_telemetry.elapsed() >= Duration::from_millis(80) {
                last_telemetry = Instant::now();

                let ms = engine_handle.model_input_size();
                if ms != last_model_size {
                    last_model_size = ms;
                    let _ = transport.send_command(&fmt_model_input_size(ms));
                }

                let (in_db, out_db) = engine_handle.take_meters();
                let (mtr_cmd, mtr_state) = fmt_meters(in_db, out_db);
                if mtr_state != last_meter_state {
                    last_meter_state = mtr_state;
                    let _ = transport.send_command(&mtr_cmd);
                }

                if engine_handle.params().tuner.active {
                    let snap = engine_handle.poll_tuner();
                    let note = if snap.locked {
                        midi_note_name(snap.midi_note)
                    } else {
                        "--".to_string()
                    };
                    let cents = snap.cents.round().clamp(-50.0, 50.0) as i8;
                    let ref_hz = engine_handle.params().tuner.ref_a4.round() as u16;
                    let tun_cmd = fmt_tuner(&note, cents, ref_hz);
                    if tun_cmd != last_tuner_frame {
                        last_tuner_frame = tun_cmd.clone();
                        let _ = transport.send_command(&tun_cmd);
                    }
                }
            }
        } else {
            thread::sleep(Duration::from_millis(50));
            let _ = engine_handle.poll_tuner();
            let _ = engine_handle.take_meters();
        }
    }

    eprintln!("[aidadx-daemon] shutting down cleanly");
    running_audio.stop();
}
