mod audio;
mod engine;
mod hmi;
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
use crate::rig::RigStore;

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
    let rigs = store.list_rigs().unwrap_or_default();
    let active_rig = rigs
        .first()
        .and_then(|p| store.load_rig(p).ok())
        .unwrap_or_else(rig::RigPreset::factory_default);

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
        eprintln!("[aidadx-daemon] connected to HMI at '{addr}' and sent boot handshake");
        transport
    });

    let started = Instant::now();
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
                        eprintln!("[aidadx-hmi<-] {frame}");
                    }
                }
                Err(e) => {
                    eprintln!("[aidadx-daemon] HMI error: {e}");
                    break;
                }
            }
        } else {
            thread::sleep(Duration::from_millis(50));
        }

        let _tuner = engine_handle.poll_tuner();
        let _meters = engine_handle.take_meters();
    }

    eprintln!("[aidadx-daemon] shutting down cleanly");
    running_audio.stop();
}
