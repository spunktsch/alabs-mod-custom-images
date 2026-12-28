use std::fs::OpenOptions;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// Framed transport to the MOD Dwarf LPC177x HMI controller (`webgui` channel).
///
/// Supports both `tcp://host:port` (for `mod-hw-emulator --tcp webgui=9900`) and
/// serial device files (`/dev/ttyS3`) on real MOD Dwarf hardware.
pub struct HmiTransport {
    io: HmiIo,
    rx_buf: Vec<u8>,
}

enum HmiIo {
    Tcp(TcpStream),
    Serial(std::fs::File),
}

impl HmiTransport {
    pub fn connect(addr: &str) -> Result<Self, String> {
        if let Some(host_port) = addr.strip_prefix("tcp://") {
            let stream = TcpStream::connect(host_port)
                .map_err(|e| format!("failed to connect HMI TCP '{host_port}': {e}"))?;
            stream
                .set_read_timeout(Some(Duration::from_millis(50)))
                .map_err(|e| format!("failed to set HMI TCP read timeout: {e}"))?;
            stream
                .set_nodelay(true)
                .map_err(|e| format!("failed to set HMI TCP nodelay: {e}"))?;
            Ok(Self {
                io: HmiIo::Tcp(stream),
                rx_buf: Vec::with_capacity(256),
            })
        } else {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(addr)
                .map_err(|e| format!("failed to open HMI serial '{addr}': {e}"))?;
            Ok(Self {
                io: HmiIo::Serial(file),
                rx_buf: Vec::with_capacity(256),
            })
        }
    }

    /// Sends one null-terminated MOD controller protocol command (e.g. `"boot 4 0 0 0 0 0"`).
    pub fn send_command(&mut self, cmd: &str) -> Result<(), String> {
        let mut frame = Vec::with_capacity(cmd.len() + 1);
        frame.extend_from_slice(cmd.as_bytes());
        frame.push(0);
        match &mut self.io {
            HmiIo::Tcp(s) => s.write_all(&frame).and_then(|_| s.flush()),
            HmiIo::Serial(f) => f.write_all(&frame).and_then(|_| f.flush()),
        }
        .map_err(|e| format!("HMI write failed for '{cmd}': {e}"))
    }

    /// Performs the standard MOD Dwarf boot handshake, bringing the controller out of the
    /// boot splash and into the native AIDA-X HMI screen.
    pub fn send_boot(&mut self, brightness: u8) -> Result<(), String> {
        let level = brightness.min(4);
        self.send_command(&format!("boot {level} 0 0 0 0 0"))
    }

    /// Non-blocking / short-timeout poll that returns any complete null-terminated frames
    /// received from the LPC177x controller.
    pub fn poll_frames(&mut self) -> Result<Vec<String>, String> {
        let mut tmp = [0u8; 256];
        let read_res = match &mut self.io {
            HmiIo::Tcp(s) => s.read(&mut tmp),
            HmiIo::Serial(f) => f.read(&mut tmp),
        };

        match read_res {
            Ok(0) => return Err("HMI connection closed".to_string()),
            Ok(n) => self.rx_buf.extend_from_slice(&tmp[..n]),
            Err(e)
                if e.kind() == io::ErrorKind::WouldBlock
                    || e.kind() == io::ErrorKind::TimedOut => {}
            Err(e) => return Err(format!("HMI read error: {e}")),
        }

        Ok(extract_null_frames(&mut self.rx_buf))
    }
}

/// Extracts all complete `\0`-delimited UTF-8 frames from `buf`, keeping any trailing partial
/// bytes in `buf` for the next read.
pub fn extract_null_frames(buf: &mut Vec<u8>) -> Vec<String> {
    let mut frames = Vec::new();
    while let Some(pos) = buf.iter().position(|&b| b == 0) {
        let raw: Vec<u8> = buf.drain(..=pos).collect();
        let body = &raw[..raw.len().saturating_sub(1)];
        if !body.is_empty() {
            frames.push(String::from_utf8_lossy(body).into_owned());
        }
    }
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_multiple_null_delimited_frames_and_preserves_partial() {
        let mut buf = b"r 0\0ax_p 6 3.5\0partial".to_vec();
        let frames = extract_null_frames(&mut buf);
        assert_eq!(frames, vec!["r 0".to_string(), "ax_p 6 3.5".to_string()]);
        assert_eq!(buf, b"partial");
    }
}
