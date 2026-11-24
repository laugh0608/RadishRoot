use super::{script, validate};
use crate::error::{Error, Result};
use std::{
    fs,
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
struct ShellCase {
    mode: String,
    id: [u8; 16],
}
pub struct Session {
    socket: PathBuf,
    serial: PathBuf,
    directory: PathBuf,
    shell_case: Option<ShellCase>,
    stream: Option<UnixStream>,
    input: Vec<u8>,
    sent: usize,
    first_seq: usize,
    acknowledged: usize,
    offset: u64,
    batch: usize,
    last_progress: Instant,
    done: Option<Instant>,
}
impl Session {
    pub fn new(
        socket: &Path,
        serial: &Path,
        directory: &Path,
        mode: &str,
        id: [u8; 16],
    ) -> Result<Self> {
        Self::from_input(
            socket,
            serial,
            directory,
            script(mode, id)?,
            if mode == super::at06::MODE { 8 } else { 1 },
            0,
            Some(ShellCase {
                mode: mode.into(),
                id,
            }),
        )
    }
    pub fn for_input(
        socket: &Path,
        serial: &Path,
        directory: &Path,
        input: Vec<u8>,
        first_seq: usize,
        batch: usize,
    ) -> Result<Self> {
        Self::from_input(socket, serial, directory, input, batch, first_seq, None)
    }
    fn from_input(
        socket: &Path,
        serial: &Path,
        directory: &Path,
        input: Vec<u8>,
        batch: usize,
        first_seq: usize,
        shell_case: Option<ShellCase>,
    ) -> Result<Self> {
        fs::write(directory.join("console-input.bin"), &input)?;
        Ok(Self {
            socket: socket.into(),
            serial: serial.into(),
            directory: directory.into(),
            shell_case,
            stream: None,
            input,
            sent: 0,
            batch,
            first_seq,
            acknowledged: 0,
            offset: 0,
            last_progress: Instant::now(),
            done: None,
        })
    }
    pub fn poll(&mut self) -> Result<bool> {
        let output = crate::vm_graphics::read_serial_from(&self.serial, self.offset)?;
        self.offset += output.len() as u64;
        if output
            .lines()
            .any(|l| l.starts_with("RR:T") && l.contains(":FAIL "))
        {
            return Err(Error::new("shell-guest", "failure terminal"));
        }
        if self.stream.is_none() {
            if !output.contains("RR:CONSOLE:READY ") {
                return Ok(false);
            }
            let stream = UnixStream::connect(&self.socket)?;
            stream.set_nonblocking(true)?;
            self.stream = Some(stream);
            self.last_progress = Instant::now();
        }
        let stream = self.stream.as_mut().unwrap();
        let mut buffer = [0u8; 4096];
        // 及时消费字符后端输出，不能依赖日志而让 socket 回压阻塞 guest。
        for _ in 0..32 {
            match stream.read(&mut buffer) {
                Ok(0) => break,
                Ok(_) => (),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e.into()),
            }
        }
        if let Some(done) = self.done {
            return Ok(done.elapsed() >= Duration::from_millis(250));
        }
        if let Some(case) = &self.shell_case
            && output
                .lines()
                .any(|l| l == format!("RR:T09:READY mode={}", case.mode))
        {
            if self.sent != self.input.len() {
                return Err(Error::new("shell-input", "guest ended before all input"));
            }
            let full = crate::vm_graphics::read_serial(&self.serial)?;
            let output = full.as_str();
            validate(output, &case.mode, case.id)?;
            for (name, bad) in [
                (
                    "missing-reply",
                    output
                        .lines()
                        .filter(|l| !l.starts_with("RR:CONSOLE:REPLY "))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                (
                    "false-success",
                    output.replace("\"ok\":false", "\"ok\":true"),
                ),
                (
                    "missing-stop",
                    output
                        .lines()
                        .filter(|l| !l.starts_with("RR:T09:STOP "))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
            ] {
                // reopen 只有成功结果；另以错误启动身份作负对照。
                let bad = if name == "false-success" && case.mode == "t09-reopen" {
                    output.replace(
                        &format!("boot_id={:032x}", u128::from_be_bytes(case.id)),
                        "boot_id=0",
                    )
                } else {
                    bad
                };
                if validate(&bad, &case.mode, case.id).is_ok() {
                    return Err(Error::new("shell-negative", name));
                }
                fs::write(self.directory.join(format!("negative-{name}.log")), bad)?;
            }
            self.done = Some(Instant::now());
            return Ok(false);
        }
        if self.last_progress.elapsed() > Duration::from_secs(5) {
            return Err(Error::new(
                "shell-input",
                "no input acknowledgement within 5 seconds",
            ));
        }
        if let Some(seq) = output
            .lines()
            .filter_map(|l| l.strip_prefix("RR:CONSOLE:INPUT seq="))
            .next_back()
        {
            self.acknowledged = seq
                .parse::<usize>()
                .map_err(|_| Error::new("shell-input", "bad sequence"))?;
        }
        let acknowledged = self
            .acknowledged
            .checked_sub(self.first_seq)
            .ok_or_else(|| Error::new("shell-input", "missing previous receipts"))?;
        if self.shell_case.is_none()
            && acknowledged == self.input.len()
            && self.sent == self.input.len()
        {
            return Ok(true);
        }
        if acknowledged > self.sent {
            return Err(Error::new("shell-input", "acknowledged unsent bytes"));
        }
        if acknowledged == self.sent && self.sent < self.input.len() {
            // 长行按小批次送入 16550 的 16 字节 FIFO。每批的最后一个字节
            // 也得到 guest 回执后才送下一批，验证器仍逐个核对完整回执序列。
            let end = (self.sent + self.batch).min(self.input.len());
            match stream.write(&self.input[self.sent..end]) {
                Ok(n) if n > 0 => {
                    self.sent += n;
                    self.last_progress = Instant::now()
                }
                Ok(_) => return Err(Error::new("shell-input", "zero write")),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => (),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(false)
    }
}
