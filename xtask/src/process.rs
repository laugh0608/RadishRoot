use crate::error::{Error, Result};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub fn directory(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        directory_existing(parent)?;
    }
    match fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => directory_existing(path),
        Err(e) => Err(e.into()),
    }
}
fn directory_existing(path: &Path) -> Result<()> {
    for ancestor in path.ancestors() {
        let meta = fs::symlink_metadata(ancestor)?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(Error::new(
                "output-path",
                format!("not a real directory: {}", ancestor.display()),
            ));
        }
    }
    Ok(())
}
pub fn reject_output_symlinks(path: &Path) -> Result<()> {
    directory_existing(path)?;
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(Error::new(
                "output-path",
                format!("symlink in output tree: {}", entry.path().display()),
            ));
        }
        if kind.is_dir() {
            reject_output_symlinks(&entry.path())?;
        } else if !kind.is_file() {
            return Err(Error::new("output-path", "non-regular output entry"));
        }
    }
    Ok(())
}
pub fn unique_directory(parent: &Path, prefix: &str) -> Result<PathBuf> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| Error::new("clock", e.to_string()))?
        .as_nanos();
    reserve_directory(parent, prefix, stamp)
}
fn reserve_directory(parent: &Path, prefix: &str, stamp: u128) -> Result<PathBuf> {
    directory_existing(parent)?;
    // 墙钟精度不保证同一进程的并行调用有不同时间戳。序号不重置、不复用目录。
    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT_DIRECTORY
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
        .map_err(|_| Error::new("output-path", "directory sequence exhausted"))?;
    let path = parent.join(format!(
        "{prefix}-{}-{stamp}-{sequence}",
        std::process::id()
    ));
    fs::create_dir(&path)?; // collision is a failure; never reuse or delete another run
    Ok(path)
}
fn create(path: &Path) -> Result<File> {
    Ok(OpenOptions::new().write(true).create_new(true).open(path)?)
}
fn read_output(path: &Path) -> Result<String> {
    let file = File::open(path)?;
    if file.metadata()?.len() > 2 * 1024 * 1024 {
        return Err(Error::new(
            "output-limit",
            "child output exceeds 2 MiB; see run log",
        ));
    }
    let mut text = String::new();
    file.take(2 * 1024 * 1024 + 1).read_to_string(&mut text)?;
    Ok(text)
}

#[derive(PartialEq, Eq)]
enum VmExit {
    Observed,
    Power,
    Interrupted,
}

/// 本次运行中已启动的来宾进程和新制备的盘，重开同一盘只增加进程数。
#[derive(Default)]
pub(super) struct VmResources {
    pub starts: usize,
    pub boot_images: usize,
    pub data_clones: usize,
}

impl std::fmt::Display for VmResources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} VM starts; boot_or_source_images={} data_clones={}",
            self.starts, self.boot_images, self.data_clones
        )
    }
}

pub struct Runner {
    pub dir: PathBuf,
    pub timeout: Duration,
    pub(super) vm: VmResources,
    sequence: usize,
    report: File,
}
impl Runner {
    pub fn new(dir: PathBuf, timeout: Duration) -> Result<Self> {
        let mut report = create(&dir.join("steps.txt"))?;
        writeln!(report, "timeout_seconds={}", timeout.as_secs_f64())?;
        Ok(Self {
            dir,
            timeout,
            vm: VmResources::default(),
            sequence: 0,
            report,
        })
    }
    pub fn record(&mut self, line: &str) -> Result<()> {
        writeln!(self.report, "{line}")?;
        self.report.flush()?;
        Ok(())
    }
    pub fn run(&mut self, command: &mut Command) -> Result<String> {
        self.run_inner(command, None, None, VmExit::Observed)
    }
    pub fn boot(&mut self, command: &mut Command, serial: &Path, runtime: bool) -> Result<String> {
        self.run_inner(command, Some((serial, runtime)), None, VmExit::Observed)
    }
    pub fn interactive(
        &mut self,
        command: &mut Command,
        serial: &Path,
        monitor: &mut dyn FnMut() -> Result<bool>,
    ) -> Result<String> {
        self.run_inner(
            command,
            Some((serial, false)),
            Some(monitor),
            VmExit::Observed,
        )
    }
    /// 仅供显式电源验收：允许自然退出，QMP guest 原因由调用方独立验证。
    pub fn power_vm(
        &mut self,
        command: &mut Command,
        serial: &Path,
        monitor: &mut dyn FnMut() -> Result<bool>,
    ) -> Result<String> {
        self.run_inner(command, Some((serial, false)), Some(monitor), VmExit::Power)
    }
    pub fn interrupt_vm(
        &mut self,
        command: &mut Command,
        serial: &Path,
        monitor: &mut dyn FnMut() -> Result<bool>,
    ) -> Result<String> {
        self.run_inner(
            command,
            Some((serial, false)),
            Some(monitor),
            VmExit::Interrupted,
        )
    }
    fn run_inner(
        &mut self,
        command: &mut Command,
        serial: Option<(&Path, bool)>,
        mut monitor: Option<&mut dyn FnMut() -> Result<bool>>,
        exit: VmExit,
    ) -> Result<String> {
        self.sequence += 1;
        let prefix = format!("{:03}", self.sequence);
        let stdout = self.dir.join(format!("{prefix}.stdout"));
        let stderr = self.dir.join(format!("{prefix}.stderr"));
        self.record(&format!(
            "{prefix} program={:?} args={:?}",
            command.get_program(),
            command.get_args().collect::<Vec<_>>()
        ))?;
        command
            .env("RUSTUP_AUTO_INSTALL", "0")
            .stdin(Stdio::null())
            .stdout(create(&stdout)?)
            .stderr(create(&stderr)?)
            .process_group(0);
        let started = Instant::now();
        let mut child = command
            .spawn()
            .map_err(|e| Error::new("spawn", e.to_string()))?;
        // 只计带来宾串口的运行，排除工具进程和 qemu --version 等探测。
        if serial.is_some() {
            self.vm.starts += 1;
        }
        let pid = child.id();
        self.record(&format!("{prefix} started_pid={pid}"))?;
        // The child creates its own process group before exec. Only this group is signalled.
        let mut timed_out = false;
        let mut observed = false;
        let mut terminal_since = None;
        let mut prior_length = 0;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if started.elapsed() < self.timeout => {
                    if let Some(callback) = monitor.as_mut() {
                        match callback() {
                            Ok(true) => {
                                observed = true;
                                break stop_and_wait(&mut child, pid)?;
                            }
                            Ok(false) => {}
                            Err(error) => {
                                stop_and_wait(&mut child, pid)?;
                                self.record(&format!(
                                    "{prefix} pid={pid} monitor_error={} elapsed_ms={} reaped=1",
                                    error.kind,
                                    started.elapsed().as_millis()
                                ))?;
                                return Err(error);
                            }
                        }
                    } else if let Some((path, runtime)) = serial {
                        let output = match read_output(path) {
                            Ok(output) => output,
                            Err(error) => {
                                stop_and_wait(&mut child, pid)?;
                                return Err(error);
                            }
                        };
                        let terminal = output.lines().any(|line| {
                            (runtime && line.starts_with("RR:T06:READY "))
                                || (!runtime && line.starts_with("RR:T05:READY "))
                                || line.starts_with("RR:T05:FAIL ")
                                || line.starts_with("RR:T08:READY ")
                                || line.starts_with("RR:T08:FAIL ")
                                || (!runtime && line.starts_with("RR:T04:READY "))
                                || line.starts_with("RR:T06:FAIL ")
                                || line.starts_with("RR:T04:FAIL ")
                                || line.starts_with("RR:T03:FAIL ")
                                || line.starts_with("RR:T02:FAIL ")
                        });
                        if terminal && (terminal_since.is_none() || output.len() != prior_length) {
                            terminal_since = Some(Instant::now());
                        }
                        prior_length = output.len();
                        if terminal_since.is_some_and(|t| t.elapsed() >= Duration::from_millis(250))
                        {
                            observed = true;
                            break stop_and_wait(&mut child, pid)?;
                        }
                    }
                    thread::sleep(Duration::from_millis(10))
                }
                Ok(None) => {
                    timed_out = true;
                    break stop_and_wait(&mut child, pid)?;
                }
                Err(e) => {
                    stop_and_wait(&mut child, pid)?;
                    return Err(Error::new("wait", e.to_string()));
                }
            }
        };
        // Also stop any descendants left behind by an exited parent.
        kill_group(pid)?;
        self.record(&format!(
            "{prefix} pid={pid} code={:?} signal={:?} timeout={timed_out} host_stopped_after_terminal={observed} elapsed_ms={}",
            status.code(),
            status.signal(),
            started.elapsed().as_millis()
        ))?;
        if timed_out {
            return Err(Error {
                kind: "timeout",
                detail: format!("child group {pid} stopped; logs: {}", self.dir.display()),
                exit: 124,
            });
        }
        if let Some((path, _)) = serial {
            if exit == VmExit::Interrupted {
                if !observed || status.signal() != Some(9) {
                    return Err(Error::new(
                        "vm-interruption",
                        "expected SIGKILL during observed operation",
                    ));
                }
                // 强制结束可能切断最后一条串口记录，原始文件完整保留。
                return crate::vm_graphics::read_serial(path);
            }
            if !observed && (exit != VmExit::Power || !status.success()) {
                return Err(Error::new(
                    "vm-exited",
                    "guest exited before terminal observation; not a successful shutdown",
                ));
            }
            return read_output(path);
        }
        if !status.success() {
            return Err(Error::new(
                "child-failed",
                format!(
                    "code={:?} signal={:?}; logs: {}\n{}",
                    status.code(),
                    status.signal(),
                    self.dir.display(),
                    read_output(&stderr)?
                ),
            ));
        }
        read_output(&stdout)
    }
}
fn kill_group(pid: u32) -> Result<()> {
    let output = Command::new("/bin/kill")
        .args(["-KILL", "--", &format!("-{pid}")])
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()?;
    // Do not confuse permission/argument failures with a group that already exited.
    let message = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() && !message.contains("No such process") {
        return Err(Error::new(
            "reap",
            format!("cannot signal task process group {pid}: {message}"),
        ));
    }
    Ok(())
}
fn stop_and_wait(child: &mut std::process::Child, pid: u32) -> Result<std::process::ExitStatus> {
    kill_group(pid)?;
    Ok(child.wait()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn runner() -> Runner {
        let parent = std::env::temp_dir().canonicalize().unwrap();
        Runner::new(
            unique_directory(&parent, "radishroot-process-test").unwrap(),
            Duration::from_millis(150),
        )
        .unwrap()
    }
    #[test]
    fn equal_timestamps_never_reuse_a_directory() {
        let r = runner();
        let paths = thread::scope(|scope| {
            let handles = (0..16)
                .map(|_| scope.spawn(|| reserve_directory(&r.dir, "same-tick", 42).unwrap()))
                .collect::<Vec<_>>();
            handles
                .into_iter()
                .map(|h| h.join().unwrap())
                .collect::<Vec<_>>()
        });
        let distinct = paths.iter().collect::<std::collections::BTreeSet<_>>();
        assert_eq!(distinct.len(), 16);
        assert!(paths.iter().all(|p| p.is_dir()));
        fs::remove_dir_all(&r.dir).unwrap();
    }
    #[test]
    fn child_failure_and_spawn_failure_are_errors() {
        let mut r = runner();
        let e = r
            .run(Command::new("/bin/sh").args(["-c", "exit 7"]))
            .unwrap_err();
        assert_eq!(e.kind, "child-failed");
        assert!(e.detail.contains("Some(7)"));
        assert_eq!(
            r.run(&mut Command::new(r.dir.join("absent")))
                .unwrap_err()
                .kind,
            "spawn"
        );
        fs::remove_dir_all(&r.dir).unwrap();
    }
    #[test]
    fn signal_and_output_creation_failure_are_not_success() {
        let mut r = runner();
        let error = r
            .run(Command::new("/bin/sh").args(["-c", "kill -TERM $$"]))
            .unwrap_err();
        assert_eq!(error.kind, "child-failed");
        assert!(error.detail.contains("signal=Some(15)"));
        let conflict = r.dir.join("002.stdout");
        fs::write(&conflict, "existing evidence").unwrap();
        assert!(r.run(&mut Command::new("/usr/bin/true")).is_err());
        assert_eq!(fs::read_to_string(&conflict).unwrap(), "existing evidence");
        fs::remove_dir_all(&r.dir).unwrap();
    }
    #[test]
    fn timeout_stops_descendant_before_delayed_write() {
        let mut r = runner();
        let marker = r.dir.join("unexpected");
        let e = r
            .run(
                Command::new("/bin/sh")
                    .args(["-c", "(sleep 0.5; touch \"$1\") & wait", "test"])
                    .arg(&marker),
            )
            .unwrap_err();
        assert_eq!(e.exit, 124);
        thread::sleep(Duration::from_millis(600));
        assert!(!marker.exists(), "descendant survived group timeout");
        fs::remove_dir_all(&r.dir).unwrap();
    }
    #[test]
    fn boot_monitor_requires_terminal_then_stops_only_owned_child() {
        let mut r = runner();
        r.timeout = Duration::from_secs(2);
        let serial = r.dir.join("serial.log");
        fs::write(&serial, "").unwrap();
        r.run(&mut Command::new("/usr/bin/true")).unwrap();
        assert_eq!(
            r.boot(&mut Command::new(r.dir.join("absent")), &serial, false)
                .unwrap_err()
                .kind,
            "spawn"
        );
        assert_eq!(r.vm.starts, 0);
        let output = r
            .boot(
                Command::new("/bin/sh")
                    .args([
                        "-c",
                        "echo 'RR:T04:READY mode=probe' > \"$1\"; sleep 5",
                        "test",
                    ])
                    .arg(&serial),
                &serial,
                false,
            )
            .unwrap();
        assert!(output.contains("READY"));
        assert_eq!(r.vm.starts, 1);
        fs::write(&serial, "").unwrap();
        assert_eq!(
            r.boot(
                Command::new("/bin/sh").args(["-c", "exit 0"]),
                &serial,
                false
            )
            .unwrap_err()
            .kind,
            "vm-exited"
        );
        r.timeout = Duration::from_millis(100);
        assert_eq!(
            r.boot(
                Command::new("/bin/sh").args(["-c", "sleep 5"]),
                &serial,
                false
            )
            .unwrap_err()
            .exit,
            124
        );
        assert_eq!(r.vm.starts, 3);
        fs::remove_dir_all(&r.dir).unwrap();
    }
    #[test]
    fn interruption_requires_observed_kill_and_preserves_partial_record() {
        let mut r = runner();
        r.timeout = Duration::from_secs(2);
        let serial = r.dir.join("serial.log");
        let raw = b"progress=4096\nframe=\xe7";
        fs::write(&serial, raw).unwrap();
        let output = r
            .interrupt_vm(Command::new("/bin/sleep").arg("5"), &serial, &mut || {
                Ok(true)
            })
            .unwrap();
        assert_eq!(output, "progress=4096\n");
        assert_eq!(fs::read(&serial).unwrap(), raw);
        let error = r
            .interrupt_vm(&mut Command::new("/usr/bin/true"), &serial, &mut || {
                Ok(false)
            })
            .unwrap_err();
        assert_eq!(error.kind, "vm-interruption");
        fs::remove_dir_all(&r.dir).unwrap();
    }
    #[test]
    fn runtime_monitor_does_not_stop_at_storage_ready() {
        let mut r = runner();
        r.timeout = Duration::from_secs(3);
        let serial = r.dir.join("serial.log");
        fs::write(&serial, "").unwrap();
        let output = r.boot(Command::new("/bin/sh").args(["-c", "echo 'RR:T04:READY mode=probe' > \"$1\"; sleep 0.5; echo 'RR:T06:READY mode=normal' >> \"$1\"; sleep 5", "test"]).arg(&serial),&serial,true).unwrap();
        assert!(output.contains("RR:T06:READY mode=normal"));
        fs::remove_dir_all(&r.dir).unwrap();
    }
    #[test]
    fn output_symlink_is_rejected() {
        let r = runner();
        let link = r.dir.join("link");
        std::os::unix::fs::symlink(std::env::temp_dir(), &link).unwrap();
        assert_eq!(directory(&link).unwrap_err().kind, "output-path");
        assert!(unique_directory(&link, "forbidden").is_err());
        assert!(reject_output_symlinks(&r.dir).is_err());
        fs::remove_dir_all(&r.dir).unwrap();
    }
}
