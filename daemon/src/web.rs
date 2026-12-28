use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

const BRIDGE_JS: &str = include_str!("../bridge/dwarf-bridge.js");

/// Actions dispatched from HTTP requests to the daemon's main control loop.
#[derive(Debug, Clone, PartialEq)]
pub enum WebAction {
    SetParam { id: u32, value: f32 },
    SelectRig { index: usize },
    SaveRig { name: String },
    ImportRig {
        name: String,
        slug: String,
        activate: bool,
        params: BTreeMap<u32, f32>,
        model_filename: Option<String>,
        model_bytes: Option<Vec<u8>>,
        cabinet_filename: Option<String>,
        cabinet_bytes: Option<Vec<u8>>,
    },
    UploadModel { filename: String, bytes: Vec<u8> },
    UploadCabinet { filename: String, bytes: Vec<u8> },
    DrumAudition { pad: usize, velocity: u8 },
    SetDrumPattern { json: String },
    SetDrumConfig { json: String },
    UploadDrumMidi { filename: String, bytes: Vec<u8> },
    ResetXruns,
    ResetCpuPeak,
    SetAudioGain { control: String, value: u8 },
    SetInputGainDb { channel: String, gain_db: f32 },
    Reboot,
    EnterUpdateMode,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WebBlockCpuEntry {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub cpu_pct: f32,
    pub peak_pct: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WebSystemTelemetry {
    pub dsp_load_pct: f32,
    pub dsp_peak_pct: f32,
    pub block_cpu: Vec<WebBlockCpuEntry>,
    pub cpu_pct: f32,
    pub temp_c: f32,
    pub mem_used_mb: u32,
    pub mem_total_mb: u32,
    pub xruns: u32,
    pub sample_rate: u32,
    pub buffer_size: u32,
    pub headphone_gain: u8,
    pub input_l_stage: u8,
    pub input_r_stage: u8,
    /// MOD OS 1.15 RC2 real-world analog input gain (`0.0..=+24.0 dB` in `0.5 dB` steps).
    pub input_l_gain_db: f32,
    pub input_r_gain_db: f32,
    /// Maximum analog input headroom in dBu (`+12.0 dBu - gain_db`).
    pub input_l_max_dbu: f32,
    pub input_r_max_dbu: f32,
    /// Maximum analog line output level in dBu (`+12.0 dBu`).
    pub output_max_dbu: f32,
    /// Live input/output levels in dBFS (`-96.0..=0.0`).
    pub in_level_db: f32,
    pub out_level_db: f32,
    pub os_version: String,
    pub system_rev: String,
    pub controller_rev: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct WebGateTelemetry {
    pub gain_reduction_db: f32,
    pub key_level_db: f32,
    pub state: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WebTunerTelemetry {
    pub freq_hz: f32,
    pub cents: f32,
    pub clarity: f32,
    pub midi_note: i32,
    pub locked: bool,
}

impl Default for WebTunerTelemetry {
    fn default() -> Self {
        Self {
            freq_hz: 0.0,
            cents: 0.0,
            clarity: 0.0,
            midi_note: -1,
            locked: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebDrumTelemetry {
    pub playing: bool,
    pub current_step: u32,
    pub current_bar: u32,
    pub beat_pulse_counter: u32,
    pub count_in_remaining: u32,
    pub active_voices: u32,
    pub pad_hit_mask: u32,
}

/// Shared read-only snapshot served by `GET /api/state` and streamed via `GET /api/events`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WebStateSnapshot {
    pub active_rig_index: usize,
    pub active_rig_name: String,
    pub rigs: Vec<String>,
    pub active_model: String,
    pub models: Vec<String>,
    pub cabinets: Vec<String>,
    pub params: BTreeMap<u32, f32>,
    pub model_input_size: u32,
    pub hmi_connected: bool,
    pub meter_in_pct: u8,
    pub meter_out_pct: u8,
    pub meter_clip: bool,
    pub gate: WebGateTelemetry,
    pub tuner: WebTunerTelemetry,
    pub drums: WebDrumTelemetry,
    pub system: WebSystemTelemetry,
    pub version: u64,
}

#[derive(Deserialize)]
struct ParamBody {
    id: u32,
    value: f32,
}

#[derive(Deserialize)]
struct DrumAuditionBody {
    pad: usize,
    velocity: u8,
}

#[derive(Deserialize)]
struct AudioGainBody {
    control: String,
    value: u8,
}

#[derive(Deserialize)]
struct InputGainDbBody {
    channel: String,
    gain_db: f32,
}

#[derive(Deserialize)]
struct SelectRigBody {
    index: usize,
}

#[derive(Deserialize)]
struct SaveRigBody {
    name: String,
}

#[derive(Deserialize)]
struct ImportRigBody {
    name: String,
    #[serde(default)]
    slug: String,
    #[serde(default = "default_true")]
    activate_immediately: bool,
    #[serde(default)]
    legacy_params: BTreeMap<u32, f32>,
    #[serde(default)]
    extended_params: BTreeMap<u32, f32>,
    #[serde(default)]
    model_filename: Option<String>,
    #[serde(default)]
    model_json: Option<String>,
    #[serde(default)]
    cabinet_filename: Option<String>,
    #[serde(default)]
    cabinet_wav_base64: Option<String>,
}

fn default_true() -> bool {
    true
}

fn decode_base64(input: &str) -> Result<Vec<u8>, &'static str> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let cleaned: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if cleaned.len() % 4 != 0 {
        return Err("invalid base64 length");
    }
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for chunk in cleaned.chunks_exact(4) {
        let v0 = val(chunk[0]).ok_or("invalid base64")?;
        let v1 = val(chunk[1]).ok_or("invalid base64")?;
        out.push((v0 << 2) | (v1 >> 4));
        if chunk[2] != b'=' {
            let v2 = val(chunk[2]).ok_or("invalid base64")?;
            out.push((v1 << 4) | (v2 >> 2));
            if chunk[3] != b'=' {
                let v3 = val(chunk[3]).ok_or("invalid base64")?;
                out.push((v2 << 6) | v3);
            }
        }
    }
    Ok(out)
}

/// Spawns a lightweight, zero-async-runtime HTTP/1.1 + SSE server serving the upstream
/// AIDA-X Web UI from `webui_dir` (with `/dwarf-bridge.js` injected into `index.html`).
pub fn spawn_http_server(
    bind_addr: &str,
    webui_dir: PathBuf,
    shared_state: Arc<Mutex<WebStateSnapshot>>,
    action_tx: Sender<WebAction>,
) -> Result<(), String> {
    let listener = TcpListener::bind(bind_addr)
        .map_err(|e| format!("failed to bind HTTP server on '{bind_addr}': {e}"))?;
    let addr = bind_addr.to_string();

    thread::Builder::new()
        .name("aidax-http".into())
        .spawn(move || {
            eprintln!(
                "[aidadx-web] serving AIDA-X Companion UI from '{}' on http://{addr}",
                webui_dir.display()
            );
            for stream in listener.incoming().flatten() {
                let dir = webui_dir.clone();
                let st = shared_state.clone();
                let tx = action_tx.clone();
                let _ = thread::Builder::new()
                    .name("aidax-http-conn".into())
                    .spawn(move || handle_connection(stream, &dir, &st, &tx));
            }
        })
        .map_err(|e| format!("failed to spawn HTTP thread: {e}"))?;

    Ok(())
}

fn handle_connection(
    mut stream: TcpStream,
    webui_dir: &Path,
    shared_state: &Arc<Mutex<WebStateSnapshot>>,
    action_tx: &Sender<WebAction>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let mut req_parts = request_line.split_whitespace();
    let method = req_parts.next().unwrap_or("");
    let raw_target = req_parts.next().unwrap_or("/");

    let mut content_length: usize = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            }
        }
    }

    let (path, query) = raw_target
        .split_once('?')
        .unwrap_or((raw_target, ""));

    // Cap uploads at 16 MiB to protect embedded RAM on MOD Dwarf
    const MAX_BODY_LEN: usize = 16 * 1024 * 1024;
    if content_length > MAX_BODY_LEN {
        write_response(
            &mut stream,
            "413 Payload Too Large",
            "application/json",
            b"{\"ok\":false,\"error\":\"payload too large\"}",
        );
        return;
    }

    let mut body = Vec::new();
    if content_length > 0 {
        body.resize(content_length, 0);
        if reader.read_exact(&mut body).is_err() {
            write_response(&mut stream, "400 Bad Request", "text/plain", b"truncated body");
            return;
        }
    }

    match (method, path) {
        ("GET", "/api/state") => {
            let json = {
                let guard = shared_state.lock().unwrap();
                serde_json::to_vec(&*guard).unwrap_or_else(|_| b"{}".to_vec())
            };
            write_response(&mut stream, "200 OK", "application/json", &json);
        }
        ("GET", "/api/events") => {
            serve_sse(&mut stream, shared_state);
        }
        ("POST", "/api/param") => match serde_json::from_slice::<ParamBody>(&body) {
            Ok(p) => {
                let _ = action_tx.send(WebAction::SetParam {
                    id: p.id,
                    value: p.value,
                });
                write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
            }
            Err(_) => write_response(&mut stream, "400 Bad Request", "application/json", b"{\"error\":\"invalid param\"}"),
        },
        ("POST", "/api/rig/select") => match serde_json::from_slice::<SelectRigBody>(&body) {
            Ok(req) => {
                let _ = action_tx.send(WebAction::SelectRig { index: req.index });
                thread::sleep(Duration::from_millis(60));
                let json = serde_json::to_vec(&*shared_state.lock().unwrap()).unwrap_or_default();
                write_response(&mut stream, "200 OK", "application/json", &json);
            }
            Err(_) => write_response(&mut stream, "400 Bad Request", "application/json", b"{\"error\":\"invalid index\"}"),
        },
        ("POST", "/api/rig/save") => match serde_json::from_slice::<SaveRigBody>(&body) {
            Ok(req) if !req.name.trim().is_empty() => {
                let _ = action_tx.send(WebAction::SaveRig {
                    name: req.name.trim().to_string(),
                });
                thread::sleep(Duration::from_millis(60));
                let json = serde_json::to_vec(&*shared_state.lock().unwrap()).unwrap_or_default();
                write_response(&mut stream, "200 OK", "application/json", &json);
            }
            _ => write_response(&mut stream, "400 Bad Request", "application/json", b"{\"error\":\"invalid name\"}"),
        },
        ("POST", "/api/rigs/import") => match serde_json::from_slice::<ImportRigBody>(&body) {
            Ok(req) if !req.name.trim().is_empty() => {
                let activate = if query.split('&').any(|kv| kv == "activate=0" || kv == "activate=false") {
                    false
                } else if query.split('&').any(|kv| kv == "activate=1" || kv == "activate=true") {
                    true
                } else {
                    req.activate_immediately
                };
                let mut params = req.legacy_params;
                for (id, val) in req.extended_params {
                    if id != 76 && val.is_finite() {
                        params.insert(id, val);
                    }
                }
                let cabinet_bytes = match req.cabinet_wav_base64.as_deref() {
                    Some(b64) => match decode_base64(b64) {
                        Ok(b) => Some(b),
                        Err(e) => {
                            let err = format!("{{\"ok\":false,\"error\":\"{e}\"}}");
                            write_response(&mut stream, "400 Bad Request", "application/json", err.as_bytes());
                            return;
                        }
                    },
                    None => None,
                };
                let model_bytes = req.model_json.map(|s| s.into_bytes());
                let name = req.name.trim().to_string();
                let slug = req.slug.trim().to_string();
                let _ = action_tx.send(WebAction::ImportRig {
                    name: name.clone(),
                    slug,
                    activate,
                    params,
                    model_filename: req.model_filename,
                    model_bytes,
                    cabinet_filename: req.cabinet_filename,
                    cabinet_bytes,
                });
                thread::sleep(Duration::from_millis(80));
                let resp = serde_json::json!({
                    "ok": true,
                    "activated": activate,
                    "message": format!("Rig '{name}' live on MOD Dwarf"),
                })
                .to_string();
                write_response(&mut stream, "200 OK", "application/json", resp.as_bytes());
            }
            _ => write_response(
                &mut stream,
                "400 Bad Request",
                "application/json",
                b"{\"ok\":false,\"error\":\"invalid rig import payload\"}",
            ),
        },
        ("POST", "/api/upload/model") => {
            let filename = match extract_query_param(query, "name") {
                Some(name) if name.is_empty() => {
                    write_response(
                        &mut stream,
                        "400 Bad Request",
                        "application/json",
                        b"{\"ok\":false,\"error\":\"invalid filename\"}",
                    );
                    return;
                }
                Some(name) => name,
                None => "uploaded.json".into(),
            };
            let _ = action_tx.send(WebAction::UploadModel { filename, bytes: body });
            write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        }
        ("POST", "/api/upload/cabinet") => {
            let filename = match extract_query_param(query, "name") {
                Some(name) if name.is_empty() => {
                    write_response(
                        &mut stream,
                        "400 Bad Request",
                        "application/json",
                        b"{\"ok\":false,\"error\":\"invalid filename\"}",
                    );
                    return;
                }
                Some(name) => name,
                None => "uploaded.wav".into(),
            };
            let _ = action_tx.send(WebAction::UploadCabinet { filename, bytes: body });
            write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        }
        ("POST", "/api/drum/audition") => match serde_json::from_slice::<DrumAuditionBody>(&body) {
            Ok(req) => {
                let _ = action_tx.send(WebAction::DrumAudition {
                    pad: req.pad,
                    velocity: req.velocity,
                });
                write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
            }
            Err(_) => write_response(
                &mut stream,
                "400 Bad Request",
                "application/json",
                b"{\"error\":\"invalid drum audition\"}",
            ),
        },
        ("POST", "/api/drum/pattern") => match String::from_utf8(body) {
            Ok(json) if !json.trim().is_empty() => {
                let _ = action_tx.send(WebAction::SetDrumPattern { json });
                write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
            }
            _ => write_response(
                &mut stream,
                "400 Bad Request",
                "application/json",
                b"{\"error\":\"invalid drum pattern\"}",
            ),
        },
        ("POST", "/api/drum/config") => match String::from_utf8(body) {
            Ok(json) if !json.trim().is_empty() => {
                let _ = action_tx.send(WebAction::SetDrumConfig { json });
                write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
            }
            _ => write_response(
                &mut stream,
                "400 Bad Request",
                "application/json",
                b"{\"error\":\"invalid drum config\"}",
            ),
        },
        ("POST", "/api/upload/drum-midi") => {
            let filename = match extract_query_param(query, "name") {
                Some(name) if name.is_empty() => {
                    write_response(
                        &mut stream,
                        "400 Bad Request",
                        "application/json",
                        b"{\"ok\":false,\"error\":\"invalid filename\"}",
                    );
                    return;
                }
                Some(name) => name,
                None => "groove.mid".into(),
            };
            let _ = action_tx.send(WebAction::UploadDrumMidi { filename, bytes: body });
            write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        }
        ("GET", "/api/system/cpu") => {
            let json = {
                let guard = shared_state.lock().unwrap();
                serde_json::json!({
                    "dsp_load_pct": guard.system.dsp_load_pct,
                    "dsp_peak_pct": guard.system.dsp_peak_pct,
                    "cpu_pct": guard.system.cpu_pct,
                    "temp_c": guard.system.temp_c,
                    "xruns": guard.system.xruns,
                    "blocks": guard.system.block_cpu,
                })
                .to_string()
            };
            write_response(&mut stream, "200 OK", "application/json", json.as_bytes());
        }
        ("POST", "/api/system/reset-xruns") => {
            let _ = action_tx.send(WebAction::ResetXruns);
            write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        }
        ("POST", "/api/system/reset-cpu-peak") => {
            let _ = action_tx.send(WebAction::ResetCpuPeak);
            write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        }
        ("POST", "/api/system/input-gain") => match serde_json::from_slice::<InputGainDbBody>(&body) {
            Ok(req) if req.gain_db.is_finite() => {
                let _ = action_tx.send(WebAction::SetInputGainDb {
                    channel: req.channel,
                    gain_db: req.gain_db,
                });
                write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
            }
            _ => write_response(
                &mut stream,
                "400 Bad Request",
                "application/json",
                b"{\"ok\":false,\"error\":\"invalid input gain\"}",
            ),
        },
        ("POST", "/api/system/audio-gain") => match serde_json::from_slice::<AudioGainBody>(&body) {
            Ok(req) => {
                let _ = action_tx.send(WebAction::SetAudioGain {
                    control: req.control,
                    value: req.value,
                });
                write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
            }
            Err(_) => write_response(
                &mut stream,
                "400 Bad Request",
                "application/json",
                b"{\"ok\":false,\"error\":\"invalid audio gain\"}",
            ),
        },
        ("POST", "/api/system/reboot") => {
            let _ = action_tx.send(WebAction::Reboot);
            write_response(
                &mut stream,
                "200 OK",
                "application/json",
                b"{\"ok\":true,\"action\":\"reboot\"}",
            );
        }
        ("POST", "/api/system/enter-update-mode") => {
            let connected = shared_state.lock().unwrap().hmi_connected;
            if !connected {
                write_response(
                    &mut stream,
                    "503 Service Unavailable",
                    "application/json",
                    b"{\"ok\":false,\"error\":\"hmi not connected\"}",
                );
                return;
            }
            let _ = action_tx.send(WebAction::EnterUpdateMode);
            write_response(
                &mut stream,
                "200 OK",
                "application/json",
                b"{\"ok\":true,\"action\":\"enter-update-mode\"}",
            );
        }
        ("GET", "/dwarf-bridge.js") => {
            write_response(
                &mut stream,
                "200 OK",
                "application/javascript; charset=utf-8",
                BRIDGE_JS.as_bytes(),
            );
        }
        ("GET", _) => {
            serve_static(stream, webui_dir, path);
        }
        _ => {
            write_response(&mut stream, "405 Method Not Allowed", "text/plain", b"method not allowed");
        }
    }
}

fn serve_sse(stream: &mut TcpStream, shared_state: &Arc<Mutex<WebStateSnapshot>>) {
    let header = "HTTP/1.1 200 OK\r\n\
                  Content-Type: text/event-stream\r\n\
                  Cache-Control: no-cache\r\n\
                  Connection: keep-alive\r\n\r\n";
    if stream.write_all(header.as_bytes()).is_err() {
        return;
    }

    let mut last_ver = u64::MAX;
    loop {
        let payload = {
            let guard = shared_state.lock().unwrap();
            if guard.version != last_ver {
                last_ver = guard.version;
                let mut val = serde_json::to_value(&*guard).unwrap_or_default();
                if let Some(obj) = val.as_object_mut() {
                    obj.insert("type".to_string(), serde_json::Value::String("state".to_string()));
                }
                Some(val.to_string())
            } else {
                None
            }
        };

        if let Some(json) = payload {
            let msg = format!("data: {json}\n\n");
            if stream.write_all(msg.as_bytes()).is_err() || stream.flush().is_err() {
                break;
            }
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn serve_static(mut stream: TcpStream, webui_dir: &Path, req_path: &str) {
    let rel = req_path.trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };

    let safe_path = match safe_join(webui_dir, rel) {
        Some(p) => p,
        None => {
            write_response(&mut stream, "403 Forbidden", "text/plain", b"forbidden");
            return;
        }
    };

    let bytes = match fs::read(&safe_path) {
        Ok(b) => b,
        Err(_) => {
            write_response(&mut stream, "404 Not Found", "text/plain", b"not found");
            return;
        }
    };

    if rel == "index.html" {
        let html = String::from_utf8_lossy(&bytes);
        if html.contains("data-dwarf-native") {
            write_response(&mut stream, "200 OK", "text/html; charset=utf-8", &bytes);
        } else {
            let injected = if let Some(pos) = html.rfind("</body>") {
                let mut out = String::with_capacity(html.len() + 48);
                out.push_str(&html[..pos]);
                out.push_str("  <script src=\"/dwarf-bridge.js\"></script>\n");
                out.push_str(&html[pos..]);
                out
            } else {
                format!("{html}\n<script src=\"/dwarf-bridge.js\"></script>\n")
            };
            write_response(&mut stream, "200 OK", "text/html; charset=utf-8", injected.as_bytes());
        }
    } else {
        write_response(&mut stream, "200 OK", content_type_for(&safe_path), &bytes);
    }
}

fn safe_join(base: &Path, rel: &str) -> Option<PathBuf> {
    let mut out = base.to_path_buf();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(seg) => out.push(seg),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out)
}

fn content_type_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn extract_query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(sanitize_filename(v));
            }
        }
    }
    None
}

pub fn sanitize_filename(raw: &str) -> String {
    raw.replace("%20", " ")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        .collect::<String>()
        .trim_matches('.')
        .to_string()
}

fn write_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: {content_type}\r\n\
         Cache-Control: no-cache\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_path_traversal() {
        let base = Path::new("/srv/webui");
        assert!(safe_join(base, "../etc/passwd").is_none());
        assert_eq!(
            safe_join(base, "plates/knob-cream.png"),
            Some(PathBuf::from("/srv/webui/plates/knob-cream.png"))
        );
    }

    #[test]
    fn sanitizes_upload_filenames() {
        assert_eq!(sanitize_filename("../my%20amp.aidax"), "my amp.aidax");
    }

    fn spawn_test_server(
        hmi_connected: bool,
    ) -> (String, std::sync::mpsc::Receiver<WebAction>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().unwrap().port();
        drop(listener);

        let bind_addr = format!("127.0.0.1:{port}");
        let mut snap = WebStateSnapshot::default();
        snap.hmi_connected = hmi_connected;
        let shared = Arc::new(Mutex::new(snap));
        let (tx, rx) = std::sync::mpsc::channel();
        spawn_http_server(&bind_addr, PathBuf::from("."), shared, tx)
            .expect("spawn_http_server failed");
        (bind_addr, rx)
    }

    fn send_raw_http(addr: &str, req: &[u8]) -> String {
        let mut stream = TcpStream::connect(addr).expect("connect to test HTTP server");
        stream.write_all(req).unwrap();
        stream.flush().unwrap();
        let mut resp = String::new();
        stream.read_to_string(&mut resp).unwrap();
        resp
    }

    #[test]
    fn enter_update_mode_endpoint_dispatches_action() {
        let (bind_addr, rx) = spawn_test_server(true);
        let resp = send_raw_http(
            &bind_addr,
            b"POST /api/system/enter-update-mode HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\n\r\n",
        );
        assert!(resp.starts_with("HTTP/1.1 200 OK\r\n"), "unexpected status: {resp}");
        assert!(
            resp.contains("{\"ok\":true,\"action\":\"enter-update-mode\"}"),
            "unexpected body: {resp}"
        );

        let action = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("expected WebAction::EnterUpdateMode");
        assert_eq!(action, WebAction::EnterUpdateMode);
    }

    #[test]
    fn enter_update_mode_returns_503_when_hmi_disconnected() {
        let (bind_addr, rx) = spawn_test_server(false);
        let resp = send_raw_http(
            &bind_addr,
            b"POST /api/system/enter-update-mode HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\n\r\n",
        );
        assert!(
            resp.starts_with("HTTP/1.1 503 Service Unavailable\r\n"),
            "unexpected status: {resp}"
        );
        assert!(
            resp.contains("{\"ok\":false,\"error\":\"hmi not connected\"}"),
            "unexpected body: {resp}"
        );
        assert!(
            rx.recv_timeout(Duration::from_millis(100)).is_err(),
            "should not dispatch EnterUpdateMode when HMI is disconnected"
        );
    }

    #[test]
    fn upload_rejects_payload_over_16_mib_with_413() {
        let (bind_addr, rx) = spawn_test_server(true);
        let resp = send_raw_http(
            &bind_addr,
            b"POST /api/upload/model?name=huge.json HTTP/1.1\r\nHost: localhost\r\nContent-Length: 20000000\r\n\r\n",
        );
        assert!(
            resp.starts_with("HTTP/1.1 413 Payload Too Large\r\n"),
            "unexpected status: {resp}"
        );
        assert!(
            rx.recv_timeout(Duration::from_millis(100)).is_err(),
            "should not dispatch empty upload on oversized payload"
        );
    }

    #[test]
    fn upload_rejects_empty_sanitized_filename_with_400() {
        let (bind_addr, rx) = spawn_test_server(true);
        let resp = send_raw_http(
            &bind_addr,
            b"POST /api/upload/model?name=.... HTTP/1.1\r\nHost: localhost\r\nContent-Length: 2\r\n\r\n{}",
        );
        assert!(
            resp.starts_with("HTTP/1.1 400 Bad Request\r\n"),
            "unexpected status: {resp}"
        );
        assert!(
            resp.contains("{\"ok\":false,\"error\":\"invalid filename\"}"),
            "unexpected body: {resp}"
        );
        assert!(
            rx.recv_timeout(Duration::from_millis(100)).is_err(),
            "should not dispatch upload with empty sanitized filename"
        );
    }
}
