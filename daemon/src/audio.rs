#[cfg(feature = "jack")]
use std::sync::atomic::AtomicU32;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::engine::DwarfAudioProcessor;

/// Handle to a running audio thread (either JACK or paced dummy audio).
pub enum RunningAudio {
    Dummy {
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    },
    #[cfg(feature = "jack")]
    Jack {
        client: jack::AsyncClient<JackNotifications, JackProcessHandler>,
        xruns: Arc<AtomicU32>,
    },
}

impl RunningAudio {
    pub fn start_dummy(
        mut processor: DwarfAudioProcessor,
        sample_rate: f64,
        buffer_size: usize,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = stop.clone();
        let period = Duration::from_secs_f64((buffer_size as f64 / sample_rate).max(0.001));

        let thread = thread::Builder::new()
            .name("aidax-dummy-rt".into())
            .spawn(move || {
                let mut left = vec![0.0_f32; buffer_size];
                let mut right = vec![0.0_f32; buffer_size];
                while !stop_flag.load(Ordering::Relaxed) {
                    left.fill(0.0);
                    right.fill(0.0);
                    processor.process_stereo(&mut left, &mut right);
                    thread::sleep(period);
                }
            })
            .expect("failed to spawn dummy audio thread");

        Self::Dummy {
            stop,
            thread: Some(thread),
        }
    }

    #[cfg(feature = "jack")]
    pub fn start_jack(
        processor: DwarfAudioProcessor,
        client_name: &str,
    ) -> Result<(Self, f64, usize), String> {
        let (client, _status) =
            jack::Client::new(client_name, jack::ClientOptions::NO_START_SERVER)
                .map_err(|e| format!("failed to open JACK client '{client_name}': {e}"))?;
        let sr = client.sample_rate() as f64;
        let bs = client.buffer_size() as usize;

        let in_l = client
            .register_port("in_l", jack::AudioIn::default())
            .map_err(|e| format!("failed to register in_l: {e}"))?;
        let in_r = client
            .register_port("in_r", jack::AudioIn::default())
            .map_err(|e| format!("failed to register in_r: {e}"))?;
        let out_l = client
            .register_port("out_l", jack::AudioOut::default())
            .map_err(|e| format!("failed to register out_l: {e}"))?;
        let out_r = client
            .register_port("out_r", jack::AudioOut::default())
            .map_err(|e| format!("failed to register out_r: {e}"))?;

        // Lock current & future memory pages so the RT audio thread never takes page faults.
        #[cfg(target_os = "linux")]
        unsafe {
            let _ = libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE);
        }

        let handler = JackProcessHandler {
            processor,
            in_l,
            in_r,
            out_l,
            out_r,
            rt_initialized: false,
        };
        let xruns = Arc::new(AtomicU32::new(0));
        let notifications = JackNotifications {
            xruns: xruns.clone(),
        };
        let active = client
            .activate_async(notifications, handler)
            .map_err(|e| format!("failed to activate JACK client: {e}"))?;

        let actual_name = active.as_client().name();
        let connections = [
            ("system:capture_1".to_string(), format!("{actual_name}:in_l")),
            ("system:capture_2".to_string(), format!("{actual_name}:in_r")),
            (format!("{actual_name}:out_l"), "system:playback_1".to_string()),
            (format!("{actual_name}:out_r"), "system:playback_2".to_string()),
        ];
        for (src, dst) in &connections {
            if let Err(e) = active.as_client().connect_ports_by_name(src, dst) {
                eprintln!("[aidadx-audio] warning: failed to connect JACK '{src}' -> '{dst}': {e}");
            }
        }

        Ok((Self::Jack { client: active, xruns }, sr, bs))
    }

    pub fn dsp_load_pct(&self) -> f32 {
        match self {
            Self::Dummy { .. } => 0.0,
            #[cfg(feature = "jack")]
            Self::Jack { client, .. } => client.as_client().cpu_load(),
        }
    }

    pub fn xruns(&self) -> u32 {
        match self {
            Self::Dummy { .. } => 0,
            #[cfg(feature = "jack")]
            Self::Jack { xruns, .. } => xruns.load(Ordering::Relaxed),
        }
    }

    pub fn reset_xruns(&self) {
        match self {
            Self::Dummy { .. } => {}
            #[cfg(feature = "jack")]
            Self::Jack { xruns, .. } => xruns.store(0, Ordering::Relaxed),
        }
    }

    pub fn stop(mut self) {
        match &mut self {
            Self::Dummy { stop, thread } => {
                stop.store(true, Ordering::Relaxed);
                if let Some(h) = thread.take() {
                    let _ = h.join();
                }
            }
            #[cfg(feature = "jack")]
            Self::Jack { .. } => {}
        }
    }
}

#[cfg(feature = "jack")]
pub struct JackNotifications {
    xruns: Arc<AtomicU32>,
}

#[cfg(feature = "jack")]
impl jack::NotificationHandler for JackNotifications {
    fn xrun(&mut self, _: &jack::Client) -> jack::Control {
        self.xruns.fetch_add(1, Ordering::Relaxed);
        jack::Control::Continue
    }
}

#[cfg(feature = "jack")]
pub struct JackProcessHandler {
    processor: DwarfAudioProcessor,
    in_l: jack::Port<jack::AudioIn>,
    in_r: jack::Port<jack::AudioIn>,
    out_l: jack::Port<jack::AudioOut>,
    out_r: jack::Port<jack::AudioOut>,
    rt_initialized: bool,
}

#[cfg(feature = "jack")]
impl JackProcessHandler {
    #[cold]
    #[inline(never)]
    fn init_rt_thread(&mut self) {
        self.rt_initialized = true;
        // Enable ARM64 hardware Flush-to-Zero (FPCR.FZ, bit 24) + Default-NaN (FPCR.DN, bit 25)
        // so Cortex-A35 never stalls on subnormals in IIR/reverb feedback paths.
        #[cfg(target_arch = "aarch64")]
        unsafe {
            let mut fpcr: u64;
            core::arch::asm!("mrs {0}, fpcr", out(reg) fpcr, options(nomem, nostack));
            fpcr |= (1 << 24) | (1 << 25);
            core::arch::asm!("msr fpcr, {0}", in(reg) fpcr, options(nomem, nostack));
        }
        // Pin the JACK audio thread to dedicated Cortex-A35 core 3 on MOD Dwarf
        // so HTTP/HMI/Loader threads on cores 0..=2 cannot thrash L1/L2 DSP cache.
        #[cfg(target_os = "linux")]
        unsafe {
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            libc::CPU_ZERO(&mut set);
            libc::CPU_SET(3, &mut set);
            let _ = libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set);
        }
    }
}

#[cfg(feature = "jack")]
impl jack::ProcessHandler for JackProcessHandler {
    fn process(&mut self, _: &jack::Client, ps: &jack::ProcessScope) -> jack::Control {
        if !self.rt_initialized {
            self.init_rt_thread();
        }
        let src_l = self.in_l.as_slice(ps);
        let src_r = self.in_r.as_slice(ps);
        let dst_l = self.out_l.as_mut_slice(ps);
        let dst_r = self.out_r.as_mut_slice(ps);
        dst_l.copy_from_slice(src_l);
        dst_r.copy_from_slice(src_r);
        self.processor.process_stereo(dst_l, dst_r);
        jack::Control::Continue
    }
}
