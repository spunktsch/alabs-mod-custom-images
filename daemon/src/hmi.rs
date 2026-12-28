use std::fs::OpenOptions;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
#[cfg(unix)]
use std::os::unix::io::AsRawFd;

/// Default MOD Dwarf LPC177x `WEBGUI_SERIAL` (UART0) baud rate.
pub const DEFAULT_HMI_BAUD: u32 = 1_500_000;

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

#[cfg(unix)]
fn baud_to_speed(baud: u32) -> Result<libc::speed_t, String> {
    match baud {
        9_600 => Ok(libc::B9600),
        19_200 => Ok(libc::B19200),
        38_400 => Ok(libc::B38400),
        57_600 => Ok(libc::B57600),
        115_200 => Ok(libc::B115200),
        230_400 => Ok(libc::B230400),
        460_800 => Ok(libc::B460800),
        500_000 => Ok(libc::B500000),
        576_000 => Ok(libc::B576000),
        921_600 => Ok(libc::B921600),
        1_000_000 => Ok(libc::B1000000),
        1_152_000 => Ok(libc::B1152000),
        1_500_000 => Ok(libc::B1500000),
        2_000_000 => Ok(libc::B2000000),
        _ => Err(format!("unsupported serial baud rate: {baud}")),
    }
}

#[cfg(unix)]
fn configure_serial_termios(fd: libc::c_int, baud: u32) -> Result<(), String> {
    let speed = baud_to_speed(baud)?;
    let mut term: libc::termios = unsafe { std::mem::zeroed() };

    if unsafe { libc::tcgetattr(fd, &mut term) } != 0 {
        return Err(format!(
            "tcgetattr failed on HMI serial fd: {}",
            io::Error::last_os_error()
        ));
    }

    unsafe {
        libc::cfmakeraw(&mut term);
    }

    // 8N1, local receiver, no hardware/software flow control
    term.c_cflag &= !(libc::PARENB | libc::CSTOPB | libc::CSIZE | libc::CRTSCTS);
    term.c_cflag |= libc::CS8 | libc::CREAD | libc::CLOCAL;
    term.c_iflag &= !(libc::IXON | libc::IXOFF | libc::IXANY);

    if unsafe { libc::cfsetispeed(&mut term, speed) } != 0
        || unsafe { libc::cfsetospeed(&mut term, speed) } != 0
    {
        return Err(format!(
            "failed to set HMI serial baud rate to {baud}: {}",
            io::Error::last_os_error()
        ));
    }

    // Non-blocking poll with 100ms timeout (VMIN=0, VTIME=1 tenths of a second)
    // so poll_frames() never deadlocks the main loop waiting for a newline.
    term.c_cc[libc::VMIN] = 0;
    term.c_cc[libc::VTIME] = 1;

    if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &term) } != 0 {
        return Err(format!(
            "tcsetattr failed on HMI serial fd: {}",
            io::Error::last_os_error()
        ));
    }

    unsafe {
        libc::tcflush(fd, libc::TCIOFLUSH);
    }

    Ok(())
}

impl HmiTransport {
    pub fn connect(addr: &str, baud: u32) -> Result<Self, String> {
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
            let mut opts = OpenOptions::new();
            opts.read(true).write(true);
            #[cfg(unix)]
            {
                opts.custom_flags(libc::O_NOCTTY);
            }
            let file = opts
                .open(addr)
                .map_err(|e| format!("failed to open HMI serial '{addr}': {e}"))?;
            #[cfg(unix)]
            {
                let fd = file.as_raw_fd();
                if unsafe { libc::isatty(fd) } == 1 {
                    configure_serial_termios(fd, baud)?;
                }
            }
            #[cfg(not(unix))]
            {
                let _ = baud;
            }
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

    /// Sends `CMD_RESTORE` (`"restore\0"`) to instruct the LPC177x controller to reboot into
    /// USB mass-storage update/restore mode (`cli_restore(RESTORE_INIT)`).
    pub fn send_restore(&mut self) -> Result<(), String> {
        self.send_command("restore")
    }

    /// Non-blocking / short-timeout poll that returns any complete null-terminated frames
    /// received from the LPC177x controller.
    pub fn poll_frames(&mut self) -> Result<Vec<String>, String> {
        let mut tmp = [0u8; 256];
        match &mut self.io {
            HmiIo::Tcp(s) => match s.read(&mut tmp) {
                Ok(0) => return Err("HMI connection closed".to_string()),
                Ok(n) => self.rx_buf.extend_from_slice(&tmp[..n]),
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::TimedOut
                        || e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(format!("HMI read error: {e}")),
            },
            HmiIo::Serial(f) => match f.read(&mut tmp) {
                // With VMIN=0, VTIME=1, Ok(0) on a TTY indicates the 100ms read timeout
                // elapsed with no incoming bytes (not an EOF disconnect).
                Ok(0) => {}
                Ok(n) => self.rx_buf.extend_from_slice(&tmp[..n]),
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::TimedOut
                        || e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(format!("HMI serial read error: {e}")),
            },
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

    #[cfg(unix)]
    #[test]
    fn pty_serial_configures_raw_termios_polls_without_blocking_and_sends_restore() {
        use std::ffi::CStr;
        use std::fs::File;
        use std::os::unix::io::FromRawFd;
        use std::time::Instant;

        let mut master_fd: libc::c_int = -1;
        let mut slave_fd: libc::c_int = -1;
        let rc = unsafe {
            libc::openpty(
                &mut master_fd,
                &mut slave_fd,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert_eq!(rc, 0, "openpty failed");

        let slave_name_ptr = unsafe { libc::ttyname(slave_fd) };
        assert!(!slave_name_ptr.is_null(), "ttyname returned null");
        let slave_path = unsafe { CStr::from_ptr(slave_name_ptr) }
            .to_str()
            .expect("valid UTF-8 PTY path")
            .to_string();

        let mut master = unsafe { File::from_raw_fd(master_fd) };
        let _slave_guard = unsafe { File::from_raw_fd(slave_fd) };

        let mut hmi = HmiTransport::connect(&slave_path, DEFAULT_HMI_BAUD)
            .expect("HmiTransport::connect on PTY slave failed");

        // Verify termios flags on the slave TTY
        let mut term: libc::termios = unsafe { std::mem::zeroed() };
        assert_eq!(unsafe { libc::tcgetattr(slave_fd, &mut term) }, 0);
        assert_eq!(term.c_lflag & libc::ICANON, 0, "ICANON must be disabled");
        assert_eq!(term.c_lflag & libc::ECHO, 0, "ECHO must be disabled");
        assert_eq!(term.c_cflag & libc::PARENB, 0, "PARENB must be disabled");
        assert_eq!(term.c_cflag & libc::CSTOPB, 0, "CSTOPB must be disabled");
        assert_eq!(term.c_cc[libc::VMIN], 0, "VMIN must be 0");
        assert_eq!(term.c_cc[libc::VTIME], 1, "VTIME must be 1 (100ms)");

        // Idle poll_frames() must return promptly without blocking forever
        let t0 = Instant::now();
        let idle_frames = hmi.poll_frames().expect("idle poll_frames failed");
        assert!(idle_frames.is_empty());
        assert!(
            t0.elapsed() < Duration::from_millis(600),
            "poll_frames blocked too long: {:?}",
            t0.elapsed()
        );

        // Write a null-delimited frame from master and read it back via poll_frames()
        master.write_all(b"r 0\0ax_p 6 2.5\0").expect("master write failed");
        master.flush().unwrap();
        let rx_frames = hmi.poll_frames().expect("rx poll_frames failed");
        assert_eq!(rx_frames, vec!["r 0".to_string(), "ax_p 6 2.5".to_string()]);

        // Verify send_restore() transmits "restore\0"
        hmi.send_restore().expect("send_restore failed");
        let mut out = [0u8; 8];
        master.read_exact(&mut out).expect("master read failed");
        assert_eq!(&out, b"restore\0");
    }
}
