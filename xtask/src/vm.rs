use crate::{
    boot_image::{self, Manifest},
    build,
    cli::Action,
    config::Context,
    error::{Error, Result},
    process::{self, Runner},
    vm_workbench::{diagnostic_failure, diagnostic_readonly},
};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

fn executable() -> Result<PathBuf> {
    for directory in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        let candidate = directory.join("qemu-system-x86_64");
        if candidate.is_file() {
            return Ok(candidate.canonicalize()?);
        }
    }
    Err(Error::new(
        "qemu-missing",
        "install the authorized exact QEMU before running",
    ))
}

pub(super) struct Machine {
    pub qemu: PathBuf,
    pub code: PathBuf,
    pub vars: PathBuf,
    pub host_view: Option<PathBuf>,
}
pub(super) struct BootSpec<'a> {
    pub boot_disk: &'a Path,
    pub data_disk: Option<&'a Path>,
    pub readonly: bool,
    pub mode: &'a str,
}

pub(super) fn platform(
    command: &mut Command,
    manifest: &Manifest,
    gui: bool,
    hpet: bool,
) -> Result<()> {
    command.args([
        "-machine",
        &format!(
            "{},hpet={}",
            manifest.get("machine")?,
            if hpet { "on" } else { "off" }
        ),
        "-accel",
        "tcg",
        "-cpu",
        "qemu64",
        "-smp",
        manifest.get("cpus")?,
        "-m",
        manifest.get("memory_mib")?,
        "-nodefaults",
        "-display",
        if gui { "cocoa" } else { "none" },
        "-monitor",
        "none",
        "-nic",
        "none",
        "-no-reboot",
        "-device",
        "VGA",
    ]);
    Ok(())
}

pub(super) fn machine(
    context: &Context,
    runner: &mut Runner,
    manifest: &Manifest,
    need_host_view: bool,
) -> Result<Machine> {
    let qemu = executable()?;
    let version = runner.run(Command::new(&qemu).arg("--version"))?;
    let expected = format!("QEMU emulator version {}", manifest.get("qemu_version")?);
    if version.lines().next() != Some(expected.as_str()) {
        return Err(Error::new("qemu-version", version));
    }
    let share = qemu
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| Error::new("qemu-path", "missing prefix"))?
        .join("share/qemu");
    let code = share.join(manifest.get("firmware_code")?);
    let vars = share.join(manifest.get("firmware_vars")?);
    manifest.hash(runner, &code, "firmware_code_sha256")?;
    manifest.hash(runner, &vars, "firmware_vars_sha256")?;
    let host_view = if need_host_view {
        Some(crate::ui::build(context, runner, false)?)
    } else {
        None
    };
    Ok(Machine {
        qemu,
        code,
        vars,
        host_view,
    })
}
fn initial_boot_test(action: &Action) -> bool {
    matches!(
        action,
        Action::TestGraphicsCases(_)
            | Action::TestWorkbenchVm
            | Action::TestWorkbenchEquivalence
            | Action::TestWorkbenchLayout
            | Action::TestWorkbenchDiagnosticFailure { vm: true }
            | Action::TestInputLatency
            | Action::TestM1Measurement
            | Action::TestLinkVm
            | Action::TestPowerVm
            | Action::TestPowerCases(_)
            | Action::TestDiagnosticVm
            | Action::TestShellEquivalence { vm: true }
    )
}

fn initial_mode(action: &Action) -> &'static str {
    match action {
        Action::TestShellEquivalence { vm: true } => crate::vm_shell::at06::MODE,
        Action::TestWorkbenchEquivalence => crate::vm_workbench::at06::MODE,
        Action::TestWorkbenchLayout => crate::vm_workbench::at07::MODE,
        Action::TestWorkbenchDiagnosticFailure { vm: true } => diagnostic_failure::FAULT,
        Action::TestM1Measurement | Action::TestInputLatency => {
            crate::vm_workbench::measurement::MODE
        }
        Action::TestGraphicsCases(cases) => cases[0],
        _ => "",
    }
}

pub fn execute(context: &Context, runner: &mut Runner, action: &Action) -> Result<()> {
    if matches!(action, Action::Demo { gui: true }) && !cfg!(target_os = "macos") {
        return Err(Error::new("demo-platform", "Cocoa demo requires macOS"));
    }
    let manifest = Manifest::load(&context.root)?;
    let kernel = build::kernel(context, runner, true, true, initial_boot_test(action))?;
    let shell_equivalence = matches!(action, Action::TestShellEquivalence { vm: true });
    let first_mode = initial_mode(action);
    let disk = if *action == Action::TestWorkbenchHistory {
        boot_image::create_display(&context.root, runner, &manifest, &kernel, "", "1440x900x32")?
    } else {
        boot_image::create(&context.root, runner, &manifest, &kernel, first_mode)?
    };
    if *action == Action::Image {
        return Ok(());
    }
    let need_host_view = !shell_equivalence
        && !matches!(
            action,
            Action::TestStorageVm
                | Action::TestFatVm
                | Action::TestServiceVm
                | Action::TestShellVm
                | Action::TestDiagnosticVm
        );
    let machine = machine(context, runner, &manifest, need_host_view)?;
    if shell_equivalence {
        return crate::vm_shell::at06::execute(context, runner, &manifest, &machine, &disk);
    }
    if *action == Action::TestDiagnosticVm {
        crate::vm_shell::execute_diagnostic_failures(
            context, runner, &manifest, &machine, &kernel, &disk,
        )?;
        return runner.record(&format!("A1 diagnostic failures: {}", runner.vm));
    }
    if *action == Action::TestWorkbenchEquivalence {
        return crate::vm_workbench::at06::execute(context, runner, &manifest, &machine, &disk);
    }
    if *action == Action::TestWorkbenchLayout {
        return crate::vm_workbench::at07::execute(runner, &manifest, &machine, &disk);
    }
    if matches!(action, Action::TestWorkbenchDiagnosticExport { vm: true }) {
        crate::vm_workbench::diagnostic_export::execute(
            context, runner, &manifest, &machine, &disk,
        )?;
        return runner.record(&format!("A2 workbench diagnostic export: {}", runner.vm));
    }
    if matches!(action, Action::TestWorkbenchDiagnosticFailure { vm: true }) {
        diagnostic_failure::execute(context, runner, &manifest, &machine, &disk)?;
        return runner.record(&format!("A2 diagnostic FileSync failure: {}", runner.vm));
    }
    if matches!(action, Action::TestWorkbenchDiagnosticReadOnly { vm: true }) {
        diagnostic_readonly::execute(context, runner, &manifest, &machine, &disk)?;
        return runner.record(&format!("A2 read-only diagnostic export: {}", runner.vm));
    }
    if *action == Action::TestWorkbenchDirectories {
        return crate::vm_workbench::at08::execute(context, runner, &manifest, &machine, &disk);
    }
    if *action == Action::TestWorkbenchHistory {
        return crate::vm_workbench::history::execute(context, runner, &manifest, &machine, &disk);
    }
    if *action == Action::TestWorkbenchPreviews {
        return crate::vm_workbench::previews::execute(context, runner, &manifest, &machine, &disk);
    }
    if *action == Action::TestWorkbenchQueries {
        return crate::vm_workbench::queries::execute(context, runner, &manifest, &machine, &disk);
    }
    if *action == Action::TestWorkbenchStatus {
        return crate::vm_workbench::system_status::execute(
            context, runner, &manifest, &machine, &disk,
        );
    }
    if *action == Action::TestWorkbenchWriteFailures {
        return crate::vm_workbench::write_failures::execute(
            context, runner, &manifest, &machine, &disk,
        );
    }
    if *action == Action::TestWorkbenchRecovery {
        return crate::vm_workbench::recovery::execute(context, runner, &manifest, &machine, &disk);
    }
    if *action == Action::TestWorkbenchDeviceTimeout {
        return crate::vm_workbench::device_timeout::execute(
            context, runner, &manifest, &machine, &disk,
        );
    }
    if *action == Action::TestWorkbenchCopyProgress {
        return crate::vm_workbench::copy_progress::execute(
            context, runner, &manifest, &machine, &disk,
        );
    }
    if *action == Action::TestWorkbenchStorageFaults {
        return crate::vm_workbench::storage_faults::execute(
            context, runner, &manifest, &machine, &disk,
        );
    }
    if *action == Action::TestWorkbenchTransfers {
        return crate::vm_workbench::transfers::execute(
            context, runner, &manifest, &machine, &disk,
        );
    }
    if *action == Action::TestPowerCycles {
        use crate::vm_workbench::at21;
        return at21::execute(
            context,
            runner,
            &manifest,
            &machine,
            at21::Source::Development(&disk),
        );
    }
    if *action == Action::TestResourceCycles {
        return crate::vm_workbench::at17::execute(
            context, runner, &manifest, &machine, &kernel, &disk,
        );
    }
    if *action == Action::TestInputLatency {
        return crate::vm_workbench::at18::execute(context, runner, &manifest, &machine, &disk);
    }
    if *action == Action::TestM1Measurement {
        return crate::vm_workbench::measurement::execute(runner, &manifest, &machine, &disk);
    }
    if let Action::Demo { gui } = action {
        return crate::vm_workbench::execute_demo(
            context,
            runner,
            &manifest,
            &machine,
            &disk,
            crate::vm_workbench::DemoMode::Development { gui: *gui },
        );
    }
    if *action == Action::TestWorkbenchVm {
        return crate::vm_workbench::execute(context, runner, &manifest, &machine, &kernel, &disk);
    }
    if matches!(action, Action::TestPowerVm | Action::TestPowerCases(_)) {
        return crate::vm_workbench::execute_power(
            context,
            runner,
            &manifest,
            &machine,
            &kernel,
            &disk,
            match action {
                Action::TestPowerCases(cases) => cases,
                _ => &crate::vm_workbench::POWER_CASES,
            },
        );
    }
    if *action == Action::TestLinkVm {
        return crate::vm_workbench::execute_link(
            context, runner, &manifest, &machine, &kernel, &disk,
        );
    }
    if let Action::TestGraphicsCases(cases) = action {
        for (index, mode) in cases.iter().enumerate() {
            let selected_disk = if index == 0 {
                disk.clone()
            } else {
                boot_image::create(&context.root, runner, &manifest, &kernel, mode)?
            };
            boot(
                runner,
                &manifest,
                &machine,
                BootSpec {
                    boot_disk: &selected_disk,
                    data_disk: None,
                    readonly: true,
                    mode,
                },
            )?;
            println!("graphics {mode}: verified");
        }
        return runner.record(&format!(
            "selected T07 cases complete: {}; not the full suite",
            cases.join(",")
        ));
    }
    let repetitions = match action {
        Action::TestVm => 10,
        Action::TestStorageVm
        | Action::TestFatVm
        | Action::TestServiceVm
        | Action::TestShellVm
        | Action::TestDiagnosticVm => 0,
        _ => 1,
    };
    for number in 1..=repetitions {
        boot_configured(
            runner,
            &manifest,
            &machine,
            BootSpec {
                boot_disk: &disk,
                data_disk: None,
                readonly: true,
                mode: "",
            },
            number == 1 && matches!(action, Action::TestVm | Action::TestGraphicsVm),
            *action == Action::RunGui,
            None,
        )?;
        println!("normal boot {number}/{repetitions}: verified");
    }
    crate::digest(&disk, runner)?;
    if matches!(
        action,
        Action::TestVm
            | Action::TestStorageVm
            | Action::TestFatVm
            | Action::TestServiceVm
            | Action::TestShellVm
            | Action::TestDiagnosticVm
            | Action::TestRuntimeVm
            | Action::TestGraphicsVm
    ) {
        let kernel = build::kernel(context, runner, true, true, true)?;
        for fault in [
            "unsupported-protocol",
            "missing-response",
            "invalid-framebuffer",
            "panic",
            "t03-invalid-range",
            "t03-bad-capability",
            "t03-dma-timeout",
        ] {
            if matches!(
                action,
                Action::TestStorageVm
                    | Action::TestFatVm
                    | Action::TestServiceVm
                    | Action::TestShellVm
                    | Action::TestDiagnosticVm
                    | Action::TestRuntimeVm
                    | Action::TestGraphicsVm
            ) {
                break;
            }
            let disk = boot_image::create(&context.root, runner, &manifest, &kernel, fault)?;
            boot(
                runner,
                &manifest,
                &machine,
                BootSpec {
                    boot_disk: &disk,
                    data_disk: None,
                    readonly: true,
                    mode: fault,
                },
            )?;
            println!("fault {fault}: verified stop");
        }
        if matches!(action, Action::TestVm | Action::TestStorageVm) {
            crate::vm_storage::execute(context, runner, &manifest, &machine, &kernel, &disk)?;
        }
        if matches!(action, Action::TestVm | Action::TestFatVm) {
            crate::vm_fat::execute(context, runner, &manifest, &machine, &kernel, &disk)?;
        }
        if matches!(action, Action::TestVm | Action::TestServiceVm) {
            crate::vm_service::execute(context, runner, &manifest, &machine, &kernel, &disk)?;
        }
        if matches!(action, Action::TestVm | Action::TestShellVm) {
            crate::vm_shell::execute(context, runner, &manifest, &machine, &kernel, &disk)?;
        }
        if matches!(action, Action::TestVm | Action::TestRuntimeVm) {
            crate::vm_runtime::execute(
                context,
                runner,
                &manifest,
                &machine,
                &kernel,
                &disk,
                crate::vm_runtime::CASES,
            )?;
        }
        if matches!(action, Action::TestVm | Action::TestGraphicsVm) {
            crate::vm_graphics::execute(context, runner, &manifest, &machine, &kernel)?;
        }
        if *action == Action::TestVm {
            crate::vm_workbench::execute(context, runner, &manifest, &machine, &kernel, &disk)?;
            crate::vm_workbench::execute_link(
                context, runner, &manifest, &machine, &kernel, &disk,
            )?;
            crate::vm_workbench::execute_power(
                context,
                runner,
                &manifest,
                &machine,
                &kernel,
                &disk,
                &crate::vm_workbench::POWER_CASES,
            )?;
        }
    }
    if *action == Action::TestVm {
        return runner.record(&full_suite_summary(&runner.vm));
    }
    if *action == Action::TestShellVm {
        return runner.record(&format!(
            "T09 console cases complete: {}; A1 diagnostic export and independent FAT / JSON verified; no full suite or shutdown claim",
            runner.vm
        ));
    }
    runner.record(if *action == Action::TestServiceVm {
        "T08 seven service cases complete; independent FAT comparison; standalone T02-T07 regressions not run; no guest shutdown claim"
    } else if *action == Action::TestGraphicsVm {
        "T10 normal graphics interaction and T07 nine check cases complete; standalone T02-T06 regressions not run; host termination is not guest shutdown"
    } else if *action == Action::TestRuntimeVm {
        "T06 runtime cases complete; standalone T02-T05 regressions not run; host termination is not guest shutdown"
    } else if *action == Action::TestFatVm {
        "T05 FAT cases complete; T02/T03/T04 standalone regressions not run; host termination is not guest shutdown"
    } else if *action == Action::TestStorageVm {
        "T04 storage cases complete; T02/T03 standalone regressions not run; host termination is not guest shutdown"
    } else {
        "one normal read-only boot complete; standalone fault suites not run; no guest shutdown claim"
    })
}

fn full_suite_summary(usage: &process::VmResources) -> String {
    format!(
        "T02-T12 complete: {usage}; T12 power exits require guest QMP causes and natural exit, other host terminations are not guest shutdown"
    )
}

pub(super) fn boot(
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    spec: BootSpec<'_>,
) -> Result<String> {
    boot_configured(runner, manifest, machine, spec, false, false, None)
}
pub(super) fn boot_demo(
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    boot: Option<&Path>,
    data: &Path,
    demo: crate::vm_workbench::DemoBoot,
    gui: bool,
) -> Result<String> {
    let spec = BootSpec {
        boot_disk: boot.unwrap_or(data),
        data_disk: boot.map(|_| data),
        readonly: matches!(demo, crate::vm_workbench::DemoBoot::Reopen { .. }),
        mode: "",
    };
    boot_configured(
        runner,
        manifest,
        machine,
        spec,
        false,
        gui,
        Some(WorkbenchBoot::Demo(demo)),
    )
}

pub(super) fn boot_directories(
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    source: &Path,
    data: &Path,
    readonly: bool,
) -> Result<String> {
    boot_workbench(
        runner,
        manifest,
        machine,
        source,
        data,
        readonly,
        crate::vm_workbench::at08::mode(readonly),
    )
}

pub(super) fn boot_workbench(
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    source: &Path,
    data: &Path,
    readonly: bool,
    scenario: &'static str,
) -> Result<String> {
    let spec = BootSpec {
        boot_disk: source,
        data_disk: Some(data),
        readonly,
        mode: "",
    };
    boot_workbench_scenario(runner, manifest, machine, spec, scenario)
}

pub(super) fn boot_workbench_scenario(
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    spec: BootSpec<'_>,
    scenario: &'static str,
) -> Result<String> {
    boot_configured(
        runner,
        manifest,
        machine,
        spec,
        false,
        false,
        Some(WorkbenchBoot::Scenario(scenario)),
    )
}

enum WorkbenchBoot {
    Demo(crate::vm_workbench::DemoBoot),
    Scenario(&'static str),
    Recovery(crate::vm_workbench::recovery::Boot),
}

pub(super) fn boot_recovery(
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    spec: BootSpec<'_>,
    recovery: crate::vm_workbench::recovery::Boot,
) -> Result<String> {
    boot_configured(
        runner,
        manifest,
        machine,
        spec,
        false,
        false,
        Some(WorkbenchBoot::Recovery(recovery)),
    )
}

fn boot_configured(
    runner: &mut Runner,
    manifest: &Manifest,
    machine: &Machine,
    spec: BootSpec<'_>,
    full: bool,
    gui: bool,
    workbench: Option<WorkbenchBoot>,
) -> Result<String> {
    let fault = spec.mode;
    let is_demo = matches!(workbench, Some(WorkbenchBoot::Demo(_)));
    let scripted_shutdown = workbench.is_some();
    let workbench_mode = match workbench {
        Some(WorkbenchBoot::Scenario(mode)) => mode,
        _ => fault,
    };
    let workbench_fault = fault.starts_with("t10-")
        || fault.starts_with("t11-")
        || fault.starts_with("t12-")
        || fault == crate::vm_workbench::transfers::FAILURE
        || fault == crate::vm_workbench::write_failures::WRITE_FLUSH
        || fault == crate::vm_workbench::recovery::CHANGE_GAP
        || crate::vm_workbench::device_timeout::is_case(fault);
    let disk = spec.data_disk.unwrap_or(spec.boot_disk);
    let qemu = &machine.qemu;
    let code = &machine.code;
    let vars = &machine.vars;
    let directory = process::unique_directory(&runner.dir, "boot")?;
    let native_qemu = if gui {
        let bundled =
            crate::ui::native_bundle(&directory, qemu, "RadishRoot-QEMU", "qemu-system-x86_64")?;
        crate::digest(qemu, runner)?;
        crate::digest(&bundled, runner)?;
        Some(bundled)
    } else {
        None
    };
    let writable_vars = directory.join("vars.fd");
    fs::copy(vars, &writable_vars)?;
    manifest.hash(runner, &writable_vars, "firmware_vars_sha256")?;
    let serial = directory.join("serial.log");
    fs::write(&serial, "")?;
    let console_dir = if fault.is_empty()
        || fault.starts_with("t07-")
        || fault.starts_with("t09-")
        || workbench_fault
    {
        let path = process::unique_directory(Path::new("/private/tmp"), "rr-console")?;
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
        Some(path)
    } else {
        None
    };
    let console_socket = console_dir.as_ref().map(|p| p.join("console.sock"));
    let mut command = Command::new(native_qemu.as_ref().unwrap_or(qemu));
    if gui {
        command.arg("-L").arg(
            code.parent()
                .ok_or_else(|| Error::new("qemu-share", "firmware directory"))?,
        );
    }
    platform(&mut command, manifest, gui, fault != "t06-no-hpet")?;
    command
        .arg("-serial")
        .arg(if console_socket.is_some() {
            String::from("chardev:console")
        } else {
            format!("file:{}", serial.display())
        })
        .arg("-drive")
        .arg(format!(
            "if=pflash,format=raw,unit=0,readonly=on,file={}",
            code.display()
        ))
        .arg("-drive")
        .arg(format!(
            "if=pflash,format=raw,unit=1,file={}",
            writable_vars.display()
        ))
        .arg("-drive")
        .arg(format!(
            "if=none,id=os,format=raw,cache=writeback,aio=threads,readonly={},file={}",
            if spec.readonly { "on" } else { "off" },
            disk.display()
        ))
        .args([
            "-device",
            "virtio-blk-pci,drive=os,disable-legacy=on",
            "-boot",
            "strict=on",
        ]);
    if let Some(socket) = &console_socket {
        command.arg("-chardev").arg(format!(
            "socket,id=console,path={},server=on,wait=off,logfile={},logappend=off",
            socket.display(),
            serial.display()
        ));
        runner.record(&format!("console_private_socket={}", socket.display()))?;
    }
    if spec.data_disk.is_some() {
        command
            .arg("-drive")
            .arg(format!(
                "if=none,id=boot,format=raw,readonly=on,file={}",
                spec.boot_disk.display()
            ))
            .args([
                "-device",
                "virtio-scsi-pci,id=bootctl,disable-legacy=on",
                "-device",
                "scsi-hd,drive=boot,bus=bootctl.0,bootindex=1",
            ]);
    }
    runner.record(&format!(
        "storage_boot={} data={} readonly={} cache=writeback snapshot=off",
        spec.boot_disk.display(),
        disk.display(),
        spec.readonly
    ))?;
    let graphics = fault.is_empty() || fault.starts_with("t07-") || workbench_fault;
    let socket_dir = if graphics {
        Some(process::unique_directory(
            Path::new("/private/tmp"),
            "rr-qmp",
        )?)
    } else {
        None
    };
    let socket = socket_dir.as_ref().map(|p| p.join("qmp.sock"));
    if let Some(socket) = &socket {
        command
            .arg("-qmp")
            .arg(format!("unix:{},server=on,wait=off", socket.display()));
        runner.record(&format!(
            "qmp_private_socket={} gui={gui} global_grab=off",
            socket.display()
        ))?;
    }
    // 身份是公开运行标识，不是凭据；每次启动从 OS 随机源独立生成，不复用镜像身份。
    let mut boot_id = [0u8; 16];
    std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, &mut boot_id)?;
    if boot_id == [0; 16] {
        return Err(Error::new("boot-id", "zero identity"));
    }
    let identity_path = directory.join("boot-id.bin");
    fs::write(&identity_path, boot_id)?;
    command.arg("-fw_cfg").arg(format!(
        "name=opt/radishroot/boot-id,file={}",
        identity_path.display()
    ));
    runner.record(&format!("boot_id={:032x}", u128::from_be_bytes(boot_id)))?;
    let previous = runner.timeout;
    runner.timeout = if gui && is_demo {
        previous.min(Duration::from_secs(600))
    } else if gui {
        Duration::from_secs(600)
    } else {
        previous.min(Duration::from_secs(
            manifest.number("boot_timeout_seconds")?,
        ))
    };
    let mut session = socket
        .as_ref()
        .filter(|_| fault.starts_with("t07-"))
        .map(|socket| {
            crate::vm_graphics::Session::new(&serial, socket, &directory, fault, full, gui)
        });
    let mut workbench_session = socket
        .as_ref()
        .filter(|_| fault.is_empty() || workbench_fault)
        .map(|socket| {
            let mut session = crate::vm_workbench::Session::new(
                &serial,
                socket,
                &directory,
                full,
                gui,
                workbench_mode,
                console_socket.as_deref(),
            );
            match workbench {
                Some(WorkbenchBoot::Demo(demo)) => session.demo = Some(demo),
                Some(WorkbenchBoot::Recovery(recovery)) => session.recovery = Some(recovery),
                _ => (),
            }
            session
        });
    let mut shell_session = if fault.starts_with("t09-") {
        Some(crate::vm_shell::Session::new(
            console_socket.as_ref().unwrap(),
            &serial,
            &directory,
            fault,
            boot_id,
        )?)
    } else {
        None
    };
    let output = if scripted_shutdown || fault.starts_with("t12-") {
        let session = workbench_session
            .as_mut()
            .ok_or_else(|| Error::new("power-session", "missing workbench"))?;
        if workbench_mode == crate::vm_workbench::at21::INTERRUPT {
            runner.interrupt_vm(&mut command, &serial, &mut || session.poll())
        } else if workbench_mode == diagnostic_failure::MODE {
            // 离线关机被拒绝。必须观察到专项终点并由宿主回收，提前自然退出也算失败。
            runner.interactive(&mut command, &serial, &mut || session.poll())
        } else {
            runner.power_vm(&mut command, &serial, &mut || session.poll())
        }
    } else if let Some(session) = &mut shell_session {
        runner.interactive(&mut command, &serial, &mut || session.poll())
    } else if let Some(session) = &mut session {
        runner.interactive(&mut command, &serial, &mut || session.poll())
    } else if let Some(session) = &mut workbench_session {
        runner.interactive(&mut command, &serial, &mut || session.poll())
    } else {
        runner.boot(
            &mut command,
            &serial,
            fault.is_empty() || fault.starts_with("t06-"),
        )
    };
    runner.timeout = previous;
    if let Some(socket_dir) = socket_dir {
        let path = socket_dir.join("qmp.sock");
        if path.exists() {
            fs::remove_file(&path)?;
        }
        fs::remove_dir(&socket_dir)?;
        runner.record(&format!("qmp_private_socket_removed={}", path.display()))?;
    }
    drop(shell_session);
    if let Some(console_dir) = console_dir {
        let path = console_dir.join("console.sock");
        if path.exists() {
            fs::remove_file(&path)?;
        }
        fs::remove_dir(&console_dir)?;
        runner.record(&format!(
            "console_private_socket_removed={}",
            path.display()
        ))?;
    }
    let output = output?;
    validate_size(
        &output,
        if fault.starts_with("t03-")
            || fault.starts_with("t04-")
            || fault.starts_with("t05-")
            || fault.starts_with("t06-")
            || fault.starts_with("t07-")
            || fault.starts_with("t08-")
            || fault.starts_with("t09-")
            || workbench_fault
        {
            ""
        } else {
            fault
        },
        if crate::vm_workbench::history::is_case(workbench_mode) {
            (1440, 900)
        } else if fault == "t07-resolution" {
            (800, 600)
        } else {
            (1024, 768)
        },
    )?;
    if fault.is_empty()
        || fault.starts_with("t03-")
        || fault.starts_with("t04-")
        || fault.starts_with("t05-")
        || fault.starts_with("t06-")
        || fault.starts_with("t07-")
        || fault.starts_with("t08-")
        || fault.starts_with("t09-")
        || workbench_fault
    {
        crate::vm_platform::validate(
            &output,
            if fault.starts_with("t04-")
                || fault.starts_with("t05-")
                || fault.starts_with("t06-")
                || fault.starts_with("t07-")
                || fault.starts_with("t08-")
                || fault.starts_with("t09-")
                || workbench_fault
            {
                ""
            } else {
                fault
            },
        )?;
    }
    if !scripted_shutdown
        && (fault.is_empty() || fault.starts_with("t04-") || fault.starts_with("t07-"))
    {
        crate::vm_storage::validate(&output, if fault.starts_with("t07-") { "" } else { fault })?;
    }
    if fault.starts_with("t09-") {
        crate::vm_shell::validate(&output, fault, boot_id)?;
    }
    if fault.starts_with("t08-") {
        crate::vm_service::validate(&output, fault, boot_id)?;
    }
    if fault.starts_with("t05-") {
        crate::vm_fat::validate(&output, fault)?;
    }
    if fault.is_empty() || fault.starts_with("t06-") || fault.starts_with("t07-") || workbench_fault
    {
        crate::vm_runtime::validate(
            &output,
            if fault.starts_with("t07-") || workbench_fault {
                ""
            } else {
                fault
            },
        )?;
    }
    if !scripted_shutdown && (fault.is_empty() || fault.starts_with("t07-")) {
        crate::vm_service::validate_default(&output, boot_id)?;
        crate::vm_shell::validate_default(&output, boot_id)?;
    }
    if let Some(session) = session {
        crate::vm_graphics::validate_recording(&output, fault, full, gui)?;
        crate::vm_graphics::negative_controls(&output, fault, full, gui, &directory)?;
        let host = machine
            .host_view
            .as_ref()
            .ok_or_else(|| Error::new("host-view", "missing host comparator"))?;
        crate::screen::verify(runner, host, &directory, &session.snapshots)?;
    }
    if let Some(session) = workbench_session {
        let host = machine
            .host_view
            .as_ref()
            .ok_or_else(|| Error::new("host-view", "missing workbench comparator"))?;
        crate::vm_workbench::verify(runner, host, &directory, disk, boot_id, session, &output)?;
    }
    runner.record(&format!(
        "boot={} case={fault:?} validation=pass",
        directory.display()
    ))?;
    Ok(output)
}
pub(super) fn fields(line: &str) -> Result<BTreeMap<&str, &str>> {
    let mut result = BTreeMap::new();
    for field in line.split_whitespace().skip(1) {
        let (key, value) = field
            .split_once('=')
            .ok_or_else(|| Error::new("serial-fields", "missing equals"))?;
        if result.insert(key, value).is_some() {
            return Err(Error::new("serial-fields", "duplicate key"));
        }
    }
    Ok(result)
}
pub(super) fn number(fields: &BTreeMap<&str, &str>, key: &str) -> Result<u64> {
    let text = fields
        .get(key)
        .ok_or_else(|| Error::new("serial-fields", format!("missing {key}")))?;
    let value = if let Some(hex) = text.strip_prefix("0x") {
        u64::from_str_radix(hex, 16)
    } else {
        text.parse()
    };
    value.map_err(|_| Error::new("serial-fields", format!("invalid {key}")))
}
#[cfg(test)]
pub fn validate(output: &str, fault: &str) -> Result<()> {
    validate_size(output, fault, (1024, 768))
}
fn validate_size(output: &str, fault: &str, size: (u64, u64)) -> Result<()> {
    let lines = output
        .lines()
        .filter(|line| line.starts_with("RR:T02:"))
        .collect::<Vec<_>>();
    let count = |prefix: &str| lines.iter().filter(|s| s.starts_with(prefix)).count();
    if lines.first() != Some(&"RR:T02:ENTER") || count("RR:T02:ENTER") != 1 {
        return Err(Error::new("serial-sequence", "missing or duplicate entry"));
    }
    if !fault.is_empty() {
        let code = match fault {
            "unsupported-protocol" => "BOOT_PROTOCOL",
            "missing-response" => "BOOT_RESPONSE_MISSING",
            "invalid-framebuffer" => "BOOT_FB_GEOMETRY",
            "panic" => "BOOT_PANIC",
            _ => return Err(Error::new("serial-case", "unknown case")),
        };
        let injection = format!("RR:T02:INJECT case={fault}");
        let terminal = format!("RR:T02:FAIL code={code} stage=");
        if lines.get(1) != Some(&injection.as_str())
            || count("RR:T02:INJECT") != 1
            || count("RR:T02:READY") != 0
            || count("RR:T02:FAIL") != 1
            || !lines.last().is_some_and(|line| line.starts_with(&terminal))
        {
            return Err(Error::new(
                "serial-fault",
                format!("unexpected fault sequence for {fault}"),
            ));
        }
        return Ok(());
    }
    if count("RR:T02:FAIL") != 0
        || count("RR:T02:INJECT") != 0
        || count("RR:T02:READY") != 1
        || lines.last() != Some(&"RR:T02:READY revision=6")
    {
        return Err(Error::new(
            "serial-sequence",
            "unexpected normal terminal sequence",
        ));
    }
    let map = lines
        .iter()
        .filter(|s| s.starts_with("RR:T02:MEM "))
        .map(|s| fields(s))
        .collect::<Result<Vec<_>>>()?;
    if map.is_empty() || map.len() > 256 || lines.len() != map.len() + 5 {
        return Err(Error::new("serial-map", "wrong record count"));
    }
    let mut previous = 0;
    let mut usable = 0;
    for (i, entry) in map.iter().enumerate() {
        let base = number(entry, "base")?;
        let length = number(entry, "length")?;
        if lines[i + 1]
            != lines
                .iter()
                .find(|s| s.starts_with(&format!("RR:T02:MEM index={i} ")))
                .copied()
                .unwrap_or("")
            || number(entry, "index")? != i as u64
            || length == 0
            || base < previous
        {
            return Err(Error::new(
                "serial-map",
                "unordered or overlapping memory records",
            ));
        }
        previous = base
            .checked_add(length)
            .ok_or_else(|| Error::new("serial-map", "range overflow"))?;
        if number(entry, "kind")? == 0 {
            usable += length;
        }
    }
    let one = |prefix: &str| -> Result<BTreeMap<&str, &str>> {
        if count(prefix) != 1 {
            return Err(Error::new(
                "serial-fields",
                format!("expected one {prefix}"),
            ));
        }
        fields(lines.iter().find(|s| s.starts_with(prefix)).unwrap())
    };
    let memory = one("RR:T02:MEMORY ")?;
    if number(&memory, "entries")? != map.len() as u64
        || number(&memory, "usable")? != usable
        || usable == 0
        || memory.get("reclaim") != Some(&"none")
    {
        return Err(Error::new("serial-memory", "summary differs from real map"));
    }
    let kernel = one("RR:T02:KERNEL ")?;
    let fb = one("RR:T02:FB ")?;
    if number(&kernel, "virtual")? != 0xffffffff80000000
        || number(&fb, "width")? != size.0
        || number(&fb, "height")? != size.1
        || number(&fb, "bpp")? != 32
        || number(&fb, "pitch")? < size.0 * 4
    {
        return Err(Error::new(
            "serial-layout",
            "unexpected kernel/framebuffer layout",
        ));
    }
    let fb_length = number(&fb, "pitch")?
        .checked_mul(size.1)
        .ok_or_else(|| Error::new("serial-layout", "framebuffer overflow"))?;
    for (object, length, kind) in [
        (&kernel, number(&kernel, "length")?, 6),
        (&fb, fb_length, 7),
    ] {
        let base = number(object, "physical")?;
        let end = base
            .checked_add(length)
            .filter(|_| length > 0)
            .ok_or_else(|| Error::new("serial-layout", "object overflow"))?;
        let covered = map.iter().any(|r| {
            number(r, "kind").ok() == Some(kind)
                && number(r, "base").is_ok_and(|b| b <= base)
                && number(r, "base")
                    .ok()
                    .zip(number(r, "length").ok())
                    .and_then(|(b, l)| b.checked_add(l))
                    .is_some_and(|limit| end <= limit)
        });
        if !covered {
            return Err(Error::new("serial-layout", "object not in reserved region"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_failure_injects_file_sync_only_in_the_selected_guest() {
        let guest = Action::TestWorkbenchDiagnosticFailure { vm: true };
        assert!(initial_boot_test(&guest));
        assert_eq!(initial_mode(&guest), "t10-file-sync");
        assert_ne!(diagnostic_failure::MODE, initial_mode(&guest));
        for ordinary in [
            Action::TestWorkbenchDiagnosticFailure { vm: false },
            Action::TestWorkbenchDiagnosticExport { vm: true },
            Action::TestWorkbenchWriteFailures,
            Action::TestVm,
        ] {
            assert!(!initial_boot_test(&ordinary));
            assert_eq!(initial_mode(&ordinary), "");
        }
    }

    #[test]
    fn diagnostic_readonly_uses_a_distinct_scenario_without_fault_injection() {
        let guest = Action::TestWorkbenchDiagnosticReadOnly { vm: true };
        assert!(!initial_boot_test(&guest));
        assert_eq!(initial_mode(&guest), "");
        assert_ne!(diagnostic_readonly::MODE, initial_mode(&guest));
        assert_ne!(diagnostic_readonly::MODE, diagnostic_failure::MODE);
        assert_ne!(
            diagnostic_readonly::MODE,
            crate::vm_workbench::diagnostic_export::MODE
        );
    }

    #[test]
    fn workbench_export_uses_the_regular_kernel_unlike_injected_diagnostics() {
        assert!(!initial_boot_test(&Action::TestWorkbenchDiagnosticExport {
            vm: true
        }));
        assert!(initial_boot_test(&Action::TestDiagnosticVm));
        assert!(initial_boot_test(&Action::TestWorkbenchLayout));
        assert!(initial_boot_test(&Action::TestGraphicsCases(vec![
            "t07-redraw"
        ])));
        assert!(!initial_boot_test(&Action::TestVm));
    }

    #[test]
    fn full_summary_tracks_the_extra_diagnostic_boot_and_its_two_disks() {
        // 旧候选的资源数加上一例 t09-diagnostic，仅验证摘要，不代表执行过来宾。
        let mut usage = process::VmResources {
            starts: 77,
            boot_images: 68,
            data_clones: 37,
        };
        assert!(full_suite_summary(&usage).starts_with(
            "T02-T12 complete: 77 VM starts; boot_or_source_images=68 data_clones=37;"
        ));
        usage.starts += 1;
        usage.boot_images += 1;
        usage.data_clones += 1;
        assert!(full_suite_summary(&usage).starts_with(
            "T02-T12 complete: 78 VM starts; boot_or_source_images=69 data_clones=38;"
        ));
    }

    const GOOD: &str = concat!(
        "firmware output\n",
        "RR:T02:ENTER\n",
        "RR:T02:MEM index=0 base=0x1000 length=0x1000 kind=0\n",
        "RR:T02:MEM index=1 base=0x2000 length=0x1000 kind=6\n",
        "RR:T02:MEM index=2 base=0xe0000000 length=0x300000 kind=7\n",
        "RR:T02:KERNEL physical=0x2000 length=0x1000 virtual=0xffffffff80000000\n",
        "RR:T02:FB physical=0xe0000000 width=1024 height=768 pitch=4096 bpp=32\n",
        "RR:T02:MEMORY entries=3 usable=4096 reclaim=none\n",
        "RR:T02:READY revision=6\n",
    );
    #[test]
    fn validates_facts_and_rejects_false_success() {
        assert!(validate(GOOD, "").is_ok());
        for bad in [
            GOOD.replace("usable=4096", "usable=8192"),
            GOOD.replace("kind=6", "kind=0"),
            GOOD.replace("index=1", "index=0"),
            GOOD.replace("pitch=4096", "pitch=1"),
            format!("{GOOD}RR:T02:READY revision=6\n"),
            format!("{GOOD}RR:T02:FAIL code=BOOT_PANIC stage=panic\n"),
        ] {
            assert!(validate(&bad, "").is_err());
        }
    }
    #[test]
    fn expected_fault_requires_matching_injection_and_terminal() {
        let good = "RR:T02:ENTER\nRR:T02:INJECT case=missing-response\nRR:T02:FAIL code=BOOT_RESPONSE_MISSING stage=boot-validation\n";
        assert!(validate(good, "missing-response").is_ok());
        assert!(validate(good, "panic").is_err());
        assert!(validate(good, "").is_err());
        assert!(
            validate(
                &format!("{good}RR:T02:READY revision=6\n"),
                "missing-response"
            )
            .is_err()
        );
    }
}
