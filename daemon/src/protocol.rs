use aidadx_core::pipeline::{
    DELAY_BYPASS_ID, GATE_BYPASS_ID, REVERB_BYPASS_ID, TUNER_ACTIVE_ID, TUNER_MUTE_ID,
};

/// Canonical legacy bypass indices from `aidadx_core::biquad::ParameterIndex`.
pub const NET_BYPASS_ID: u32 = 2;
pub const EQ_BYPASS_ID: u32 = 3;
pub const CABSIM_BYPASS_ID: u32 = 16;
pub const GLOBAL_BYPASS_ID: u32 = 17;

/// Parsed event received from the MOD Dwarf LPC177x controller (`webgui` UART).
#[derive(Debug, Clone, PartialEq)]
pub enum HmiEvent {
    Param { id: u32, value: f32 },
    Bypass { block: u8, enabled: bool },
    Tuner { active: bool, mute: bool },
    RigStep(i8),
    ModelStep(i8),
    Ack,
    Unknown(String),
}

pub fn parse_hmi_frame(frame: &str) -> HmiEvent {
    let trimmed = frame.trim();
    if trimmed == "r 0" || trimmed.starts_with("r ") {
        return HmiEvent::Ack;
    }

    let body = match trimmed.find("ax_") {
        Some(pos) => &trimmed[pos..],
        None => trimmed,
    };

    let mut parts = body.split_whitespace();
    match parts.next() {
        Some("ax_p") => {
            if let (Some(id_s), Some(val_s)) = (parts.next(), parts.next()) {
                if let (Ok(id), Ok(value)) = (id_s.parse::<u32>(), val_s.parse::<f32>()) {
                    return HmiEvent::Param { id, value };
                }
            }
        }
        Some("ax_b") => {
            if let (Some(blk_s), Some(en_s)) = (parts.next(), parts.next()) {
                if let (Ok(block), Ok(en)) = (blk_s.parse::<u8>(), en_s.parse::<u8>()) {
                    return HmiEvent::Bypass {
                        block,
                        enabled: en != 0,
                    };
                }
            }
        }
        Some("ax_t") => {
            if let (Some(act_s), Some(mute_s)) = (parts.next(), parts.next()) {
                if let (Ok(act), Ok(mute)) = (act_s.parse::<u8>(), mute_s.parse::<u8>()) {
                    return HmiEvent::Tuner {
                        active: act != 0,
                        mute: mute != 0,
                    };
                }
            }
        }
        Some("ax_r") => {
            if let Some(delta_s) = parts.next() {
                if let Ok(delta) = delta_s.parse::<i8>() {
                    return HmiEvent::RigStep(delta);
                }
            }
        }
        Some("ax_m") => {
            if let Some(delta_s) = parts.next() {
                if let Ok(delta) = delta_s.parse::<i8>() {
                    return HmiEvent::ModelStep(delta);
                }
            }
        }
        _ => {}
    }

    HmiEvent::Unknown(trimmed.to_string())
}

/// Maps controller block index (`0..=5` or `255` global) to its canonical `aidadx_core` bypass ID.
pub fn bypass_param_id(block: u8) -> Option<u32> {
    match block {
        255 => Some(GLOBAL_BYPASS_ID),
        0 => Some(GATE_BYPASS_ID),
        1 => Some(NET_BYPASS_ID),
        2 => Some(EQ_BYPASS_ID),
        3 => Some(CABSIM_BYPASS_ID),
        4 => Some(DELAY_BYPASS_ID),
        5 => Some(REVERB_BYPASS_ID),
        _ => None,
    }
}

pub fn tuner_active_id() -> u32 {
    TUNER_ACTIVE_ID
}

pub fn tuner_mute_id() -> u32 {
    TUNER_MUTE_ID
}

pub fn fmt_rig(idx_1based: usize, name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(16)
        .collect::<String>()
        .to_ascii_uppercase();
    format!("ax_rig {} {}", idx_1based.clamp(1, 99), clean)
}

pub fn fmt_sync_param(id: u32, value: f32) -> String {
    format!("ax_sv {id} {value:.2}")
}

pub fn fmt_model_input_size(input_size: u32) -> String {
    format!("ax_ms {}", input_size.min(3))
}

pub fn fmt_model_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("default") {
        return "ax_mn DFLT".to_string();
    }
    let fname = std::path::Path::new(trimmed)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(trimmed);
    let clean: String = fname
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(6)
        .collect::<String>()
        .to_ascii_uppercase();
    if clean.is_empty() {
        "ax_mn MODEL".to_string()
    } else {
        format!("ax_mn {clean}")
    }
}

pub fn fmt_tuner(note: &str, cents: i8, ref_hz: u16) -> String {
    format!("ax_tun {note} {} {}", cents.clamp(-50, 50), ref_hz)
}

/// Converts linear peak amplitudes (`0.0` = silence, `>= 1.0` = 0 dBFS clip) from
/// `EngineOutputs::take_meters()` into compact `0..=100` percentages and clip flag.
pub fn fmt_meters(in_peak: f32, out_peak: f32) -> (String, (u8, u8, bool)) {
    let to_pct = |peak: f32| -> u8 {
        if !peak.is_finite() || peak <= 1e-6 {
            0
        } else {
            let db = 20.0 * peak.log10();
            (aidadx_core::pipeline::normalized_level(db) * 100.0).round() as u8
        }
    };
    let in_pct = to_pct(in_peak);
    let out_pct = to_pct(out_peak);
    let clip = in_peak >= 0.99 || out_peak >= 0.99;
    let cmd = format!("ax_mtr {in_pct} {out_pct} {}", if clip { 1 } else { 0 });
    (cmd, (in_pct, out_pct, clip))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_controller_events() {
        assert_eq!(parse_hmi_frame("r 0"), HmiEvent::Ack);
        assert_eq!(
            parse_hmi_frame("ax_p 5 3.50"),
            HmiEvent::Param { id: 5, value: 3.5 }
        );
        assert_eq!(
            parse_hmi_frame("ax_b 4 1"),
            HmiEvent::Bypass {
                block: 4,
                enabled: true
            }
        );
        assert_eq!(
            parse_hmi_frame(">ax_t 1 1"),
            HmiEvent::Tuner {
                active: true,
                mute: true
            }
        );
        assert_eq!(parse_hmi_frame("ax_r -1"), HmiEvent::RigStep(-1));
        assert_eq!(parse_hmi_frame("ax_m 1"), HmiEvent::ModelStep(1));
    }

    #[test]
    fn formats_daemon_state_frames() {
        assert_eq!(fmt_rig(1, "California Clean"), "ax_rig 1 CALIFORNIA CLEAN");
        assert_eq!(fmt_sync_param(5, 1.5), "ax_sv 5 1.50");
        assert_eq!(fmt_model_input_size(1), "ax_ms 1");
        assert_eq!(fmt_model_input_size(3), "ax_ms 3");
        assert_eq!(fmt_model_name("default"), "ax_mn DFLT");
        assert_eq!(
            fmt_model_name("/data/aidax/models/evh_5150_blue.aidax"),
            "ax_mn EVH515"
        );
        assert_eq!(fmt_tuner("A2", -3, 440), "ax_tun A2 -3 440");
        let (silent_cmd, silent_state) = fmt_meters(0.0, 0.0);
        assert_eq!(silent_cmd, "ax_mtr 0 0 0");
        assert_eq!(silent_state, (0, 0, false));
        let (clip_cmd, clip_state) = fmt_meters(0.5, 1.0);
        assert_eq!(clip_cmd, "ax_mtr 85 100 1");
        assert_eq!(clip_state, (85, 100, true));
    }
}
