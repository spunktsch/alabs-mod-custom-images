use std::fs;
use std::process::Command;

use crate::web::WebSystemTelemetry;

/// Reads Linux host CPU, thermal, memory, OS release metadata, and MOD Dwarf ALSA hardware gains.
pub struct SystemMonitor {
    prev_cpu_total: u64,
    prev_cpu_idle: u64,
    os_version: String,
    system_rev: String,
    controller_rev: String,
    pub headphone_gain: u8,
    pub input_l_stage: u8,
    pub input_r_stage: u8,
}

impl SystemMonitor {
    pub fn new() -> Self {
        let (os_version, system_rev, controller_rev) = read_os_release();
        let (prev_cpu_total, prev_cpu_idle) = read_proc_stat().unwrap_or((0, 0));
        let headphone_gain = read_amixer_value("Headphone").unwrap_or(11).min(15);
        let input_l_stage = read_amixer_value("Left Gain Stage").unwrap_or(0).min(3);
        let input_r_stage = read_amixer_value("Right Gain Stage").unwrap_or(0).min(3);

        Self {
            prev_cpu_total,
            prev_cpu_idle,
            os_version,
            system_rev,
            controller_rev,
            headphone_gain,
            input_l_stage,
            input_r_stage,
        }
    }

    pub fn sample(
        &mut self,
        dsp_load_pct: f32,
        xruns: u32,
        sample_rate: u32,
        buffer_size: u32,
    ) -> WebSystemTelemetry {
        let cpu_pct = self.sample_cpu_pct();
        let temp_c = read_soc_temp_c().unwrap_or(0.0);
        let (mem_used_mb, mem_total_mb) = read_mem_mb().unwrap_or((0, 0));

        WebSystemTelemetry {
            dsp_load_pct: (dsp_load_pct * 10.0).round() / 10.0,
            cpu_pct: (cpu_pct * 10.0).round() / 10.0,
            temp_c: (temp_c * 10.0).round() / 10.0,
            mem_used_mb,
            mem_total_mb,
            xruns,
            sample_rate,
            buffer_size,
            headphone_gain: self.headphone_gain,
            input_l_stage: self.input_l_stage,
            input_r_stage: self.input_r_stage,
            os_version: self.os_version.clone(),
            system_rev: self.system_rev.clone(),
            controller_rev: self.controller_rev.clone(),
        }
    }

    pub fn set_audio_gain(&mut self, control: &str, value: u8) -> Result<(), String> {
        let (alsa_name, clamped) = match control {
            "headphone" => ("Headphone", value.min(15)),
            "input_l" => ("Left Gain Stage", value.min(3)),
            "input_r" => ("Right Gain Stage", value.min(3)),
            other => return Err(format!("unknown audio control '{other}'")),
        };

        let status = Command::new("amixer")
            .args(["sset", alsa_name, &clamped.to_string()])
            .status()
            .map_err(|e| format!("failed to run amixer: {e}"))?;

        if !status.success() {
            return Err(format!("amixer exited with status {status}"));
        }

        match control {
            "headphone" => self.headphone_gain = clamped,
            "input_l" => self.input_l_stage = clamped,
            "input_r" => self.input_r_stage = clamped,
            _ => {}
        }
        Ok(())
    }

    fn sample_cpu_pct(&mut self) -> f32 {
        let Some((total, idle)) = read_proc_stat() else {
            return 0.0;
        };
        let dt = total.saturating_sub(self.prev_cpu_total);
        let di = idle.saturating_sub(self.prev_cpu_idle);
        self.prev_cpu_total = total;
        self.prev_cpu_idle = idle;
        if dt == 0 {
            return 0.0;
        }
        let busy = dt.saturating_sub(di) as f32;
        ((busy / dt as f32) * 100.0).clamp(0.0, 100.0)
    }
}

fn read_proc_stat() -> Option<(u64, u64)> {
    let text = fs::read_to_string("/proc/stat").ok()?;
    let line = text.lines().next()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    let nums: Vec<u64> = parts.filter_map(|s| s.parse::<u64>().ok()).collect();
    if nums.len() < 4 {
        return None;
    }
    let total: u64 = nums.iter().sum();
    let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
    Some((total, idle))
}

fn read_soc_temp_c() -> Option<f32> {
    let raw = fs::read_to_string("/sys/class/thermal/thermal_zone0/temp").ok()?;
    let milli: f32 = raw.trim().parse().ok()?;
    Some(milli / 1000.0)
}

fn read_mem_mb() -> Option<(u32, u32)> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total_kb: u64 = 0;
    let mut avail_kb: u64 = 0;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next()?.parse().ok()?;
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next()?.parse().ok()?;
        }
    }
    if total_kb == 0 {
        return None;
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    Some(((used_kb / 1024) as u32, (total_kb / 1024) as u32))
}

fn read_os_release() -> (String, String, String) {
    let mut ver = "AIDA-X OS".to_string();
    let mut sys_rev = String::new();
    let mut ctrl_rev = String::new();
    if let Ok(text) = fs::read_to_string("/etc/aidax-os-release") {
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("AIDAX_OS_VERSION=") {
                ver = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("AIDAX_OS_SYSTEM_REV=") {
                sys_rev = v.trim().chars().take(8).collect();
            } else if let Some(v) = line.strip_prefix("AIDAX_OS_CONTROLLER_REV=") {
                ctrl_rev = v.trim().chars().take(8).collect();
            }
        }
    }
    (ver, sys_rev, ctrl_rev)
}

fn read_amixer_value(control: &str) -> Option<u8> {
    let out = Command::new("amixer").args(["sget", control]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Mono:") {
            for tok in trimmed.split_whitespace() {
                if let Ok(n) = tok.parse::<u8>() {
                    return Some(n);
                }
            }
        }
    }
    None
}
