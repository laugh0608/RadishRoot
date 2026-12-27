---
maintenance: living
---

# 构建、引导与设备输入

先核对[环境要求](../environment.md)、[授权与隔离](../../governance/agent-collaboration.md#系统与虚拟机操作)。以下命令按场景选用，启动数和时限用于估算，运行结论见[验收记录](../../records/README.md)。

## T01 本地入口

在仓库根使用已安装的项目工具链执行；以下命令不会安装组件或联网解析 crate。nightly 日期由 rust-toolchain.toml 定义，示例对应当前配置；默认工具链与全局环境保持不变。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask check
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --host
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask build --profile dev --fresh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask build --profile release --fresh
```

`check` 分别运行宿主 / 裸机 check、clippy（拒绝警告）和 fmt 检查；`test --host` 运行 xtask、默认无 SDL 的 host-runner 和 kernel lib 的宿主测试目标，覆盖纯引导、内存、PCI、DMA、块接口、GPT、FAT 字节流与名称、ACPI、时钟 / 等待、队列、计量、Surface / 输入 / 共享视图、文件服务与内置命令契约（不运行硬件入口或打开窗口）。`build` 实际链接并检查 ELF；这些入口均不执行 guest。`--fresh` 在本次独占目录构建并关闭增量；不带该参数时复用 target/kernel 编译缓存，但仍检查本次返回的产物。尚未实现的命令返回 2。

首次进入 Cargo 的编译发生在 xtask 启动前，应先按上述方式选择工具链；xtask 随后验证自身编译器身份、项目工具链来源与外部配置，不修改 shell、rustup override 或全局默认。当前宿主进程管理使用 Unix 进程组，目标宿主为 macOS / Linux，Windows 不在 T01 支持范围。系统需有 git、shasum 和 /bin/kill；Python 独立复核及 CI 辅助使用标准库，CI 辅助脚本需 Python 3.11+。

构建和验收动作在忽略的 target/xtask-<pid>-<时间戳>-<进程序号>/（部分早期记录无进程序号，早期 T01 记录为 target/t01-*；进程序号防止相同墙钟时间戳碰撞） 保存 steps.txt 与分步 stdout / stderr。xtask 子进程默认上限 120 秒，可加 `--timeout-secs 1..3600`；超时停止自己的进程组并回收直接子进程，返回 124；前置 / 构建 / 校验失败返回 1，参数错误返回 2。错误输出指向日志；不能将失败目录中的半成品当作成功产物。独立验收材料保存在 evidence/，其路径和候选身份见[分阶段记录](../../records/README.md)。

CI 的 install 步骤才允许从官方源安装 TOML 指定的工具链，并按 Cargo.lock 执行 `cargo fetch --locked`；本地不运行它。verify 步骤复用上述四个入口；本地验证结果不能替代 Ubuntu runner 的实际 Actions 结果。

## T02 镜像与串口入口

首次准备依赖需另行授权。获准后使用 `cargo +nightly-2026-10-13 fetch --locked`，Limine 资产准备使用 `python3 scripts/fetch-boot-assets.py --download`；这些操作联网，日常 xtask 不自动下载、安装或更新。资产存在时脚本只校验精确哈希，冲突文件不覆盖。示例使用的 Cargo 缓存位于 work/cargo-home；复用本机验收环境时为所有命令显式加 `CARGO_HOME="$PWD/work/cargo-home"`，无需修改全局配置。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask image
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask run --serial
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm
```

`image` 在新目录构建 release ELF，调用锁定的既有 Debian 工具镜像产生 1 GiB GPT / FAT32 开发盘，输出真实路径。容器禁用网络、只读根、无新增 capabilities，仅挂本次输入 / 输出普通目录，`--pull=never`；工具镜像缺失即失败。工具脚本只由 xtask 编排，参数来自 manifest，不提供第二套独立制盘入口。

T27 用同一制盘流程冻结并核验[开发镜像](../../records/acceptance/m4.md#265-t27-开发镜像候选与覆盖审查)。自 T28 起，制盘脚本还从成盘 ESP 逐件读回并比较许可材料，宿主核对容器计算的整盘 SHA-256。需要独立产物目录时使用[发行打包入口](installation.md#t28-发行打包与单盘启动)。

`run --serial` 创建镜像并完成一次无窗口 UEFI 启动、只读 GPT / DATA 探测、T08 真实服务根目录读取、T09 串口控制台初始化、T06 循环进展及 T10 工作台首帧 / 静止验证，串口保存到本次 boot-*/serial.log。`test --vm` 对正常镜像启动 10 次，再使用独立 boot-test 构建校验 4 个 T02、3 个 T03、7 个 T04、7 个 T05、7 个 T08、8 个 T09、8 个 T06、9 个 T07、3 个 T10、4 个 T11 和 8 次 T12 电源启动；当前完整成功路径预计共 78 次启动、69 张引导 / 源盘及 38 张数据副本，逻辑容量均为 1 GiB，实际稀疏占用另记。T04 覆盖写入 / flush、同盘重新启动读回、单 GPT 损坏降级、双损坏拒绝、有效副本冲突拒绝、请求超时隔离及缺少 flush 能力拒绝。`test --vm --storage-only` 复用同一存储用例实现，只运行 7 个 T04 用例，生成 8 张引导 / 源盘与 4 张数据副本；日志明确未执行 T02 / T03 独立回归，不能冒充完整套件。完整套件按资源授权运行，普通 CI 不自动执行 VM。

完整基础组的成功摘要按实际启动的来宾进程及制备的引导 / 源盘、DATA 副本分别计数。上述预算包含 T09 新增的诊断主路径，另行执行的六项 [A1 失败矩阵](diagnostics.md#诊断导出专项) 不在其中。[历史 T32 候选](../../records/acceptance/m5.md#273-t32-当前提交候选自动复核与交接刷新)实际执行 77 次，不用于估算新候选。

每次复制全新 VARS；固定 TCG、pc-q35-11.1、qemu64、1 vCPU / 512 MiB、VGA、modern VirtIO-blk，无网络，自动套件无 GUI，保留 -no-reboot。普通启动盘只读；双盘存储 / 服务 / 工作台用例由固件从只读 virtio-scsi / scsi-hd 引导，内核仅操作唯一 VirtIO-blk DATA 盘。t04-write、T05 / T08 / T09 写入及同步失败、T10 写入及失败、T11 四例和 T12 除只读例外的场景，均只打开各自专用 DATA 副本的写权限，使用 cache=writeback、aio=threads、无 snapshot；T06 timeout、T10 分页及 T12 只读同步等场景保持 DATA 只读。所有同盘重开用例与 T12 两进程重启链均按各自契约复用原 DATA，不能替换为新盘。所有盘均为任务普通文件，不挂宿主物理盘。固件路径从 QEMU 实体 prefix/share/qemu 派生并核对哈希；实际 VM 环境是 Homebrew macOS，其他安装布局未验证。

单次无窗口 QEMU 限时为 `min(--timeout-secs, 60)` 秒。除要求来宾自行关机或重启的用例外，宿主按模式观察终态、串口稳定或实际图形交互 / 静止证据后停止自己的进程组并回收，再严格校验序列。T06 独立用例等待 T06 READY / FAIL 或更早失败；正常 / T07 路径通过 QMP 等待首帧、指定交互和静止状态，T06 READY 仅是中间证据。T02–T05 独立用例保留原有终态；T08 / T09 独立用例在完成服务 / 终端断言与设备停止后以对应 READY 结束，预期业务失败仍必须有 Failed 操作和原始原因，T02 / T03 READY 只是中间阶段。T12 成功例必须有精确 guest 原因及 code=0 自然退出，失败例由宿主在保留错误证据后停止，详见[电源入口](storage-services.md#t12-正常同步与电源入口)。其他路径提前退出、无终态、非预期错误或事实不符均失败；超时返回 124。普通路径的宿主终止、致命错误后的 cli / hlt 或单纯重新打开同盘，都不代表正常电源验收。没有 UART 或 CPU 无进展时由宿主超时报告。

正常请求需真实 used token 与响应状态成功，flush 单独确认；停止时确认设备 status=0、关闭 bus master 后释放 queue。请求以 HPET 经过时间限制为 2 秒、复位为 100 毫秒，另保留请求 2000000 次、复位 100000 次独立保险；先达到次数上限时报 PollBudgetExhausted，时钟故障另报 Clock，不混称真实超时。配置一致性仍限 64 次。超时用例实际发布请求再隐藏完成观察，保留全部 DMA 与原始缓冲、拒绝释放 / 复用后 halt；不声称制造了设备物理延迟。缺 flush 用例是明确标记的能力拒绝注入；不声称 QEMU 实际未提供该能力。

写入用例在 DATA 尾部 4096 字节合成区域执行对齐与跨扇区写入并 flush；guest 退出后宿主按独立期望比较整盘，确认 ESP / GPT 及所有非目标字节不变，然后重新启动同一盘只读复核。各次构建、工具身份、命令、PID、镜像摘要、串口、VARS 与失败材料留在 target/xtask-*；后台子进程及容器结束即回收，复制证据不复制大盘。T04 不提供 FAT 文件语义、正常电源流程、GUI 或安装。

## T06 异常、时钟与循环入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --runtime-only
```

实施与失败契约统一见 [T06 实施契约与验证方案](../../topics/kernel-devices.md#t06-实施契约与验证方案)。`--runtime-only` 与其他分组互斥，复用全套同一用例函数，执行 1 次正常循环和 8 个独立用例，生成 9 张引导 / 源盘与 1 张只读 timeout DATA 副本。分组不包含 T02–T05 独立回归；T06 原始九类通过证据来自其最终 39 次套件；T07 后正常路径同时验证图形首帧，既有 T06 独立用例不变。

固定平台使用经 ACPI 表与共享 MMIO 映射校验的 64 位 HPET，period 实测 10000000 fs；PIC / PIT IRQ0 仅唤醒主循环，显式关闭并读回本地 APIC enable 位，不支持 x2APIC。IRQ 只更新原子 tick / pending 并 EOI，不分配、打印或调用文件服务。64 项 FIFO 满时拒绝新事件并计数，主循环每轮最多处理 16 项；内存统计分别报告 Usable 帧与堆范围，未知部分不计为空闲，堆不能重复加入帧分配总数。

早期 IDT 保护启动路径；最终 GDT / TSS / IDT 为 double fault 配置静态 16 KiB IST 和 4 KiB guard。致命异常、panic 与分配失败使用最多 2048 字节、每字节最多 100000 次发送轮询的紧急串口，禁止堆分配、普通锁与析构展开。page fault / double fault / OOM 通过真实机制注入；普通非法名称拒绝后仍处理合法事件。时钟停止、缺失、倒退与不一致不静默 fallback；已提交请求失败原地隔离 DMA，不退出被设备引用的栈帧。

实际结果、首次 IRQ 失败修复、独立 ELF / 磁盘 / 坏日志对照及资源统计见[验收记录 §2.17](../../records/acceptance/m1.md#217-t06-异常时钟与事件循环验收)。仅启用已批准的 x86_64 0.15.5 中断 ABI 特性，无新增包、下载、工具链或 lockfile 变化。后续新依赖或新增资源仍按任务授权，不把本轮额度延伸到 T07。

## T07 图形与输入入口

T07 默认启动在只读存储探测后建立 framebuffer 后台页、PS/2 Set 2 键盘与三字节鼠标，进入同一事件循环。T07 输入 / 显示校验页由专用 `t07-input-check` 保留完整基础回归；默认图形界面已切换到 T10 共享工作台。内建 ASCII 字体、焦点、容量拒绝和 InputReset 有可见状态；初始化失败保留串口阶段 / 端口原因，不能出现 T07 READY。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask ui --host
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask ui --host --gui
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --graphics-only
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --graphics-cases t07-input-overflow,t07-redraw
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask run --gui
```

`ui --host` 无窗口生成同视图 PPM 与状态；`--gui` 显式链接固定本机 SDL 兼容层并打开真实窗口，macOS 应用包仅在本次输出目录生成。Esc 清空输入，关闭窗口退出；失焦清除解码器与按键 / 按钮状态。GUI 单次限 600 秒，首次 host 构建单次限 600 秒；总资源仍遵循 current 预算。SDL 路径仅覆盖已确认 macOS 宿主；默认无 SDL 的 check / test 可进入 CI，不把缺失 GUI 环境当通过。

`--graphics-only` 共 10 次启动：默认 T10 工作台交互、T07 专用完整输入校验和 8 个独立注入 / 边界用例；`--graphics-cases` 只接受同一列表中的逗号分隔名称，拒绝未知 / 重复项，不创建额外正常盘，不代表全套完成。`test --vm` 包含 10 次正常、既有 29 个独立 T02–T06 用例、9 个 T07 用例、7 个 T08 用例、8 个 T09 用例、3 个 T10 用例、4 个 T11 用例和 T12 七类电源场景的 8 次启动，合计预计 78 次。QMP 使用任务私有 Unix socket、结构化 JSON、3 秒回复 / 64 KiB 上限；每例仍限 60 秒。实际接收计数决定注入进度，不能把发送数当硬件接收数。

真实 PPM 检查角点、色序、字形行、裁剪与光标，并与同状态宿主像素比较；被破坏的实际截图必须拒绝。初始化 READY 不能替代交互终态，静止后的两次观测应保持帧代次不变。Cocoa 入口关闭全局抓取，等待真实窗口键盘释放、左键释放和激活后保存证据；宿主结束 QEMU 仍不算 guest 正常关机。生成目录保留串口、状态、QMP 往返、PPM、像素报告、盘和 VARS；精确候选与运行范围见 current。
