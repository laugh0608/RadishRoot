---
maintenance: living
---

# 诊断导出、命令与故障复验

先核对[环境要求](../environment.md)、[授权与隔离](../../governance/agent-collaboration.md#系统与虚拟机操作)。以下命令按场景选用，启动数和时限用于估算，运行结论见[验收记录](../../records/README.md)。

## 诊断导出专项

[候选 A](../../planning/candidate-a.md)以同一启动内的操作与状态为准。终端执行 `diagnose export report.json`，已有目标默认拒绝。覆盖必须显式使用 `--overwrite`。关注操作的可选参数、快照采样时点及 64 KiB 限制见 [ADR 0003](../../adr/0003-diagnostic-export-candidate-a.md#诊断包契约)。

- A1 主路径使用下方 [T09](#t09-内置命令与行输入入口) 的 `--shell-only`。独立失败矩阵为 `env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --diagnostic-failures`，预计 6 次启动、7 张引导或源盘及 6 张 DATA 副本。两组独立申请资源。
- 分别核对非法路径、只读、离线、资源上限、历史淘汰及 FileSync 失败。核对结构化错误、提交身份、写入字节、持久化状态、FAT 与 DATA 外摘要。写回失败允许出现约定的残留和非零检查结果；不得将其记录成导出成功。

### A2 工作台导出专项

A2 分为可写主路径和[四组失败与边界场景](#a2-失败展示与恢复)。每次从五个 `--workbench-diagnostic-*` 选项中选一项，并显式指定 `--host` 或 `--vm`。普通 `test --host` 会运行内核用例，专项入口还会独立核对回复、画面和反例。默认 `test --vm` 不包含这五组。[参数解析](../../../xtask/src/cli.rs)和[来宾调度](../../../xtask/src/vm.rs)分别限制组合与启动范围。

#### 可写主路径

宿主入口运行[工作台用例](../../../kernel/src/workbench/tests/diagnostic/host.rs)，使用合成数据和内存 FAT，无需 QEMU、容器或虚拟盘。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --host --workbench-diagnostic-export
```

两端共用[输入序列](../../../kernel/src/workbench/tests/diagnostic/scenario.rs)。键盘打开 Export，越卷拒绝后退出。指针打开并提交带空格的相对路径 `new report.json`。对绝对路径 `/data/keep.json` 触发冲突，点击背景后仍停在取消按钮，回车取消。对 `/data/replace.json` 触发冲突后切到确认按钮再覆盖。终端同名创建必须只返回冲突，随后用 `operations` 和三次 `explain` 核对新建、取消前的冲突和覆盖。

核对四组标题和规范化目标字形、9 条命令回复、9 条服务记录及两份写入前采样的 JSON。宿主保留 `a2-host.log`、`a2-host-created.json`、`a2-host-replaced.json` 和 `steps.txt`，并对回复副本做反例检查。内存 FAT 不提供独立盘面或实际关机证据。

**可写来宾须单独授权。** 固定源码与工具身份后，使用普通 release 内核、1 次无窗口 QEMU / TCG、1 张只读引导源盘及 1 张可写 DATA 副本（各 1 GiB）。按[工具清单](../../../tools/boot/manifest.tsv)配置 1 vCPU、512 MiB、60 秒，制盘、预置、预检和退出后读回各用一次离线工具容器。入口不接受外部磁盘路径。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --vm --workbench-diagnostic-export
```

[来宾入口](../../../xtask/src/vm_workbench/diagnostic_export.rs)保留初始帧与 16 个检查点、串口、QMP 和盘摘要。要求关机请求、设备停止、QMP 来宾关机原因及进程正常退出。随后[只读检查](../../../xtask/src/vm_workbench/diagnostic_export/disk.rs)三个文件的路径、取消目标原字节、两份报告的 UTF-8、结构、卷、操作身份与历史，要求 `fsck.fat -n` 返回 0，源盘和 DATA 外字节不变。失败保留现场，不在活动盘上补做检查。

本专项独立于 [AT07 只读入口](workbench.md#t13-at07-工作台交互入口)、A1 故障矩阵及默认 VM 套件。只读、离线、资源上限、淘汰和写回失败等工作台呈现按[验收矩阵](../../planning/candidate-a.md#验收矩阵)另列。

### A2 失败展示与恢复

运行 `env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --host`。工作台诊断的[故障用例](../../../kernel/src/workbench/tests/diagnostic/failure.rs)与[超限及关注对象用例](../../../kernel/src/workbench/tests/diagnostic.rs)在宿主套件内。单独的 `--workbench-diagnostic-export` 只串联主路径，详见[分层记录](../../records/acceptance/candidate-a.md#a2-失败展示与恢复宿主复验)。

下表各项分别有 [FileSync](#a2-filesync-故障专项)、[只读卷](#a2-只读卷与输入边界专项)、[启动首错](#a2-启动首错专项)和[历史与容量](#a2-历史与容量专项)入口。来宾执行前另行确认资源，固定候选与盘身份，保留键鼠、帧、串口、操作与退出记录。确认 guest 退出后才可独立读盘。

| 场景 | 准备与输入 | 结果和盘面判据 |
| --- | --- | --- |
| FileSync 及后续离线 | 专用可写副本预置无关文件。用 boot-test 的[一次性注入](../../../kernel/src/file_runtime.rs)让首个写入来自文件区 Export，先打开详情，再关闭并查询原 ID，向另一目标再次导出 | 首次 Io / FileSync，最后完成 Write，已接受字节大于零，目标和持久化未知。第二次 Offline / Validate 使用独立 ID，不能丢失首错。记录离线关机拒绝和宿主回收，核对无关文件、残留、fsck 退出码与 DATA 外区域 |
| 只读及输入边界 | 健康只读副本。依次检查空值、根、非法名称、指针取消和有效路径 | 服务前拒绝与取消不提交，合法导出收到 ReadOnly / Validate，详情指向本次操作。正常关机后核对整盘不变 |
| 启动首错 | 专用故障副本。保留故障制作差异，分开检查无卷与有卷离线 | 无卷时文件区保留启动首错，终端可查导出拒绝。有卷时按卷诊断身份定位首错。记录退出方式，核对故障制作后的盘摘要 |
| 历史与容量 | 在同一启动中保留已淘汰、未分配和仍可查的操作 ID，使用超限快照夹具 | 区分 OperationEvicted、OperationUnavailable 和 ResourceLimit。核对命令历史、下一服务编号与目标内容。分别记录操作、命令和结果的淘汰数 |

[通用写回失败入口](../../../xtask/src/vm_workbench/write_failures.rs)使用普通写入或复制。A2 需独立核对文件区的诊断导出、当前焦点和失败详情。部分写入后禁止将已接受字节数当作盘面长度，保留实际残留和文件系统检查结果。

### A2 历史与容量专项

[专项入口](../../../xtask/src/vm_workbench/diagnostic_capacity.rs)使用同一服务和两个独立命令会话。[宿主用例](../../../kernel/src/workbench/tests/diagnostic/capacity.rs)在可写内存 FAT 预置 `keep.json`，任何块写入都会使测试失败。第二个 Shell 直接执行命令，图形侧按[场景](../../../kernel/src/workbench/tests/diagnostic/capacity/scenario.rs)操作工作台。[宿主记录](../../records/acceptance/candidate-a.md#a2-历史与容量专项宿主验证)保留回复、检查点、关键字形与反例。[单次来宾记录](../../records/acceptance/candidate-a.md#a2-历史与容量来宾与独立读盘)另列 COM1、画面、关机与独立读盘证据。原 `--workbench-history` 分组独立运行。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --host --workbench-diagnostic-capacity
```

1. 等待启动列表 1 与工作台列表 2 完成。第二会话执行 259 次 `ls /`，均应为卷外校验失败，再执行 `history`。该会话淘汰 160 条，保留命令 161–260。共享操作记录淘汰 5 条，保留操作 6–261。
2. 文件区 Export 输入 `keep.json`。快照超限应返回 `ResourceLimit`，结果淘汰数为 0，无覆盖确认或旧操作详情。图形终端向 `focus.json` 分别指定本次启动的操作 5 和 262，应返回 `OperationEvicted` 和 `OperationUnavailable`，操作淘汰数均为 5。
3. 执行 13 次 `pwd` 填满图形结果队列。显式覆盖 `keep.json` 并关注操作 261，仍应超限，此时结果淘汰数为 1。执行 `operations` 和 `history`，核对全部记录和 19 条图形命令，图形历史无淘汰，结果淘汰数增至 3。四次拒绝均无操作 ID，随后 `shutdown` 才使用操作 262。关机回复入队后结果淘汰数增至 4，核对时要区分关机前的画面与关机准备帧。宿主只核对关机准备。

**真实来宾另行授权后运行。** 按[固定清单](../../../tools/boot/manifest.tsv)使用普通 release 内核，一张只读引导盘与一张预置文件的专用可写副本，各 1 GiB 逻辑容量。制盘、预置、退出后验证各用一次固定离线容器，串行运行，每次 1 CPU、256 MiB、64 PID。QEMU / TCG 只启动一次，1 vCPU、512 MiB、1024×768、无窗口、无网络，上限 60 秒，失败不重试。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --vm --workbench-diagnostic-capacity
```

- 初始帧后通过 COM1 分批输入 1303 字节，每批至多 8 字节，逐字节核对编辑或提交及输入回执。预载完成后才操作图形工作台。按[时序判据](../../../xtask/src/vm_workbench/diagnostic_capacity/recording.rs)核对 9 个画面与对应回复。检查关键像素和字形，图形步骤未记录串口预载，不作同盘全屏重放。
- 预载前与关机命令前通过 QMP 比较 DATA 读、写、刷新次数，三者须分别不变。要求自然关机、QMP `guest-shutdown` 与进程正常退出。随后[独立复核](../../../xtask/src/vm_workbench/diagnostic_rejection/seeded.rs)源盘及预置副本各自的整盘摘要不变，DATA 仅有原字节的 `keep.json`，无 `focus.json`，`fsck.fat -n` 返回 0。失败保留原件。

### A2 启动首错专项

[宿主场景](../../../kernel/src/workbench/tests/diagnostic/startup.rs)重现默认启动探测和工作台加载。无卷从双 GPT 表头校验错误开始，禁止后续 DATA 访问。有卷时将内存 FAT 主备 BPB 中的扇区大小从 512 改为 0，走真实挂载路径。两者遇到块写入或刷新都会使测试失败。两份日志见[专项宿主记录](../../records/acceptance/candidate-a.md#a2-启动首错专项宿主验证)。[来宾与故障副本复核](../../records/acceptance/candidate-a.md#a2-启动首错来宾与故障副本复核)另列两次启动的画面、操作、退出方式与盘面证据。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --host --workbench-diagnostic-startup
```

两端共用[键鼠顺序和字形位置](../../../kernel/src/workbench/tests/diagnostic/startup/scenario.rs)与[命令判据](../../../xtask/src/vm_workbench/diagnostic_startup/trace.rs)。各自按完整启动 ID 核对操作，不能跨启动拼接。

1. 启动列表操作 1 在 Mount 失败，最后完成 Validate。工作台列表操作 2 在 Validate 收到 Offline。界面应显示列表失败，不能把空目录当作成功。
2. 文件区 Export 输入 `startup.json`，预览 `/data/startup.json`，提交后操作 3 被拒。先后点击文件区和终端详情，关闭后按导出 ID 执行 `explain`。
3. `shutdown` 对应操作 4。它和导出均为 `Offline / Validate`，没有创建、写入或持久化确认。关机拒绝后查 `volumes`、`operations`，再用下表指定的首错 ID 查询。历史只有上述四次操作。

| 启动条件 | 文件区详情 | 终端详情 | 查询首错的来源 |
| --- | --- | --- | --- |
| GPT 主备表头 CRC 均错，卷不可用 | 操作 1，Corrupt / Mount | 操作 3 | 文件区详情的完整 ID，卷表为空 |
| GPT 正常，FAT 挂载失败 | 操作 3，Offline / Validate | 操作 3 | 离线卷的 `failure_operation` 指向操作 1，原因为 `Fat(Corrupt)` |

**真实来宾另行授权后运行。** [专项入口](../../../xtask/src/vm_workbench/diagnostic_startup.rs)使用普通 release 内核。按[固定清单](../../../tools/boot/manifest.tsv)离线制盘一次，1 CPU、256 MiB。只读引导盘与两张专用副本各 1 GiB 逻辑容量。串行运行两次无窗口、无网络的 QEMU / TCG，每次 1 vCPU、512 MiB、1024×768、上限 60 秒。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --vm --workbench-diagnostic-startup
```

- 只在启动前改动新副本。第一张翻转两个 GPT 表头 CRC 字段的最低位，只读接入以防固件修复。第二张清零 DATA 相对扇区 0 和 6 的 BPB 字节 11–12，可写接入以验证服务离线门禁。逐字节核对差异范围，保留补丁和制作后整盘摘要。
- 按[串口判据](../../../xtask/src/vm_workbench/diagnostic_startup/markers.rs)核对探测、设备停止或交给服务、首错和可用状态。逐次核对实际消费输入、回复和 11 个画面，独立检查关键字形。故障副本不执行健康卷全屏重放。
- 两场均不得发出平台电源请求。完整观察后由宿主回收，提前退出或超时判失败，停止后续场次，不自动重试。确认每个进程退出后重算源盘与对应副本的 SHA-256，应分别保持不变。保留原件，不修复、不据此认定 FAT 健康或自然关机。

### A2 只读卷与输入边界专项

[宿主用例](../../../kernel/src/workbench/tests/diagnostic/readonly.rs)在内存 FAT 预置 `keep.json`，随后将块设备标记为只读，任何写请求都会使测试失败。宿主保存 `a2-readonly-host.log` 和 `steps.txt`。[宿主验收](../../records/acceptance/candidate-a.md#a2-只读卷与输入边界专项宿主验证)和[只读来宾复核](../../records/acceptance/candidate-a.md#a2-只读卷来宾与输入边界复核)分开登记。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --host --workbench-diagnostic-readonly
```

两端共用[输入与观察点](../../../kernel/src/workbench/tests/diagnostic/readonly/scenario.rs)、[状态和字形检查](../../../xtask/src/vm_workbench/diagnostic_rejection.rs)与[回复判据](../../../xtask/src/vm_workbench/diagnostic_readonly/trace.rs)。

1. 从文件区 Export 依次提交空值、两个空格、`/data`、`.`、`bad:name`、`../outside`、`a//b`。逐次核对 `InputInvalid`、编辑焦点及提示，按 Esc 退出。当前提示相同，复核时按串口消费的字符和按键区分各项。再预览 `/data/keep.json` 并用指针点击 Cancel。前述动作不得提交命令或消耗服务编号。
2. 提交相对路径 `readonly.json`，首条命令应对应操作 3，失败于 `ReadOnly / Validate`。核对无部分写入，详情和关闭后的 `explain` 一致。`volumes` 应为只读、ready、无卷故障，`operations` 只含两个列表和一次创建拒绝。最后 `shutdown` 对应操作 4，宿主只验关机准备。

**真实来宾另行授权后运行。** [来宾入口](../../../xtask/src/vm_workbench/diagnostic_readonly.rs)使用普通 release 内核，无故障注入。固定 QEMU / TCG、1 vCPU、512 MiB、1024×768、无窗口无网络、单次 60 秒上限。1 GiB 引导源盘及 1 GiB 专用副本。使用[锁定镜像](../../../tools/boot/manifest.tsv)串行执行 3 次离线容器，各 1 CPU、256 MiB，用于制盘、启动前预置、退出后只读检查。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --vm --workbench-diagnostic-readonly
```

- 仅在启动前向副本预置 `keep.json`，核对 DATA 外区域并记录预置后整盘摘要。两盘均以只读方式接入。串口须显示只读设备、初始目录仅一项，输入按实际消费的字符、按键和点击顺序核对。
- 要求设备停止、电源请求、QMP 来宾关机原因和进程正常退出。退出后按同一副本、启动 ID 和消费步骤重放 18 张画面，核对全屏像素和关键文字。重算源盘及副本的整盘摘要，两者各自须与启动前一致。
- 最后只读检查目录仅有一个 `keep.json`、字节与合成夹具完全一致、`fsck.fat -n` 返回 0。失败保留运行原件，不自动重试。

### A2 FileSync 故障专项

[宿主入口](../../../kernel/src/workbench/tests/diagnostic/file_sync.rs)在内存 FAT 上运行实际工作台，保留 `a2-filesync-host.log` 和 `steps.txt`。不需要虚拟盘、容器或 QEMU。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --host --workbench-diagnostic-failure
```

两端共用[输入与观察点](../../../kernel/src/workbench/tests/diagnostic/file_sync/scenario.rs)和[回复判据](../../../xtask/src/vm_workbench/diagnostic_failure/trace.rs)。从 Export 提交 `failed.json`，打开详情，关闭后按实际 ID 执行 `explain`。向 `/data/offline.json` 导出并核对新详情。关闭后执行 `shutdown`，再用 `volumes`、`operations` 和首次操作的 `explain` 核实卷仍离线、首次记录未被覆盖。13 个检查点含初始状态，核对两次目标、错误提示及详情字形。字节数字取自本次回复。

**来宾另行授权后运行。** [专项入口](../../../xtask/src/vm_workbench/diagnostic_failure.rs)只运行一次 `boot-test` release 内核，模式为 `t10-file-sync`。按[锁定环境](../../../tools/boot/manifest.tsv)使用无窗口 QEMU / TCG、1 vCPU、512 MiB、1024×768、60 秒上限。只读引导源盘和专用可写 DATA 副本各 1 GiB。用本地镜像串行执行制盘、预置、预检、退出后复核共 4 次离线容器，每次 1 CPU、256 MiB。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --vm --workbench-diagnostic-failure
```

1. 预检只允许 `keep.json`，核对原字节、干净 FAT 和 DATA 外区域。串口须显示同一启动、单次注入、初始查询 2 和归属首次导出 3 的失败刷新 4。
2. 核对独立的离线拒绝 5、关机拒绝 6 和后续查询，禁止电源请求。到达最后一帧后由宿主停止并等待进程退出。提前退出或超时判失败，不计为自然关机。
3. 确认退出后才[只读检查](../../../xtask/src/vm_workbench/diagnostic_failure/disk.rs)。源盘和 DATA 外字节不变，副本摘要须变化。`mdir` 和两次 `mcopy` 均须成功，仅见原字节的 `keep.json` 和零长 `failed.json`，不得出现 `offline.json`。`fsck.fat -n` 应返回 1 并报告脏标记、未引用簇和未修改文件系统。异常保留原件，禁止修复或自动重试。结果按[宿主验证](../../records/acceptance/candidate-a.md#a2-filesync-专项工具与宿主验证)与[来宾及读盘记录](../../records/acceptance/candidate-a.md#a2-filesync-来宾与故障残留)分层登记。

如需确认残留内容，仅在退出后的只读 DATA 提取件中对照预检副本、分配表和目录引用。区分服务已接受字节数、目录可读长度和未引用簇中的内容。核对启动、导出操作及采样时点，不将已接受字节数直接用作文件长度。报告采样早于写入，本次失败由操作历史与 `explain` 核对。

## T09 内置命令与行输入入口

修改命令注册表时，同步复核[手写的 help 顺序清单](../../../kernel/src/shell/tests/help-commands.txt)。宿主测试逐项比较注册表，串口测试独立核对首次帮助的全部命令名称与顺序，并比较从历史重新执行后的完整回复。清单包含 T20 的四项系统查询和 `inspect`，不从生产注册表自动生成。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --shell-only
```

`--shell-only` 与其他分组互斥。基础七例覆盖外部串口编辑 / 命令写入、同盘只读重开、只读拒绝、FileSync / VolumeSync / DeviceFlush 失败及损坏 FAT，另加一例 A1 `t09-diagnostic`，覆盖诊断导出、显式覆盖、关注操作、独立 JSON 与 FAT 校验。该组预计启动 8 次，生成 9 张引导 / 源盘、7 张专用 DATA 副本；单 VM 60 秒。宿主逐字发送并等待实际接收确认，以防 UART 输入队列溢出；未确认不能当成已输入。文件只由 guest 的共享服务创建，宿主按独立预期读回。完整基础套件和 A1 失败矩阵须分别核对。

T09 建立六个基础内置命令，T12 在同一 `kernel::shell::parser::COMMANDS` 增加 sync / reboot / shutdown，T14 增加 cd / pwd / mkdir / rm，T15 增加 mv / cp 并扩展 write。help 和所有入口共用该表。串口与图形终端共用 Command / Reply / Output、4096 字节行编辑器和历史环。每会话独占 101 个 4 KiB 页，保留 100 条完整输入。容量、提交时点与草稿回看见 [T17 输入契约](../../topics/workbench-terminal.md#t17-命令行与输入历史契约)。引号、转义、分页和 ID 规则见 [T09 实施契约](../../topics/workbench-terminal.md#t09-实施契约与验证方案)，电源扩展见 [T12 实施契约](../../topics/installation-lifecycle.md#t12-实施契约与验证方案)。`write` 默认创建，显式覆盖按 [T15 实施契约](../../topics/storage-files.md#t15-实施契约与验证方案)。`cat` 每次 4096 字节并报告 offset / eof，`ls --next` 使用服务校验过的游标。`operations` 与完整 ID 的 `explain` 查询同一记录，解析失败不伪造文件操作。记录缺失和事件淘汰明确返回。

T17 的 `history`、`clear` 均无参数。前者包含本次提交，COM1 顺序编码历史环，图形终端按预算先腾位再保存紧凑快照。后者发出一次 `cleared` 回复。图形清屏释放已有结果，并保留输入历史、目录游标与文件区详情。

工作台直接从类型回复排版表格。整数在单元格显示时才转为十进制，目录的空大小显示为横线。达到 512 行或 64 KiB 展示上限且仍有内容时，状态行注明触及的限额。终端输入区用 PageUp / PageDown 翻页，Up / Down 按钮每次滚动五行并将焦点交给输入区。详见 [T17 表格与滚动契约](../../topics/workbench-terminal.md#t17-表格展示与滚动契约)。

默认启动在 T08 服务 Ready 后建立控制台，每轮最多接收 32 字节；COM1 读写保持单 BSP 所有权，UART 库保留的 LSR 接收错误会使当前行拒绝。正常行可用左右 / Home / End / Delete、上下历史、退格、Enter；Esc 等待最多 100 ms 区分方向序列后取消，Ctrl-C 立即取消。UTF-8 / 控制序列 / 容量损坏后只接受换行或 Ctrl-C 恢复，不执行残余文本。当前不提供 ANSI 终端兼容性、PTY 或外部程序。

默认 / T07 / T09 VM 的串口改用权限 0700 任务目录内的 Unix 字符 socket，路径记为 `console_private_socket`，所有输出仍保存到 serial.log。`RR:CONSOLE:REPLY` 为转义 JSON 展示投影，保留数值、布尔、空值、文件引用、原始 bytes hex / 可解码文本，以及完整操作错误与副作用；不能把未知编码解释成文件损坏。串口编辑帧记录插入的 Unicode 标量或编辑动作及光标位置，回看时发出替换后的整行。输入确认和拒绝使用独立 CONSOLE 帧，文件内容中的换行不会伪造验收记录。

既有 `run --serial` 仍在默认服务 / 图形首帧和静止检查完成后自动结束，`--shell-only` 则由宿主完成外部命令后结束；没有新增常驻终端窗口。图形终端、输出滚动与双面板的接入见 T10。真实结果、宿主 / guest 逐字段等价性、负对照和资源见[验收记录 §2.21](../../records/acceptance/m1.md#221-t09-最小终端与操作记录验收)。

## T19 共享查询预检与执行

查询源在 `shell::parser::COMMANDS` 中显式登记。管道首段支持 `ls [path]`、`help` 及 T20 状态源，后段支持 `where`、`select` 和 `sort`。`select` 可选列由上一段的 schema 决定，当前最宽的 `volumes` 为 9 列。该段最多 18 个词元，包含动词、列名和未加引号的逗号。其他段最多 8 个词元，整行限 4096 个 UTF-8 字节。共享 Shell 从终端当前目录解析路径，逐段绑定字段和字面量。普通 `ls`、`ls --next` 与独立修改命令沿用各自的行为。[T19 查询管道契约](../../topics/workbench-terminal.md#t19-查询管道契约)

`xtask test --host` 通过共享 Shell、串口输入和工作台提交命令。阶段校验失败时，`error.kind="query"`，`stage` 从 1 起算，并返回 `code` 和 `token`。`Syntax` 与 `InvalidPath` 另含 `cause`。例如 `ls | select name | sort size_bytes` 在第 3 段返回 `UnknownField` 和 `size_bytes`。宿主分别核对计划中的列、比较符和字面量，以及实际后端调用计数、原操作序号和待续页游标。

成功的类型化查询输出 `kind="table"`，有序 `schema` 和 `records` 共用列序。`RowLimit` 和 `ByteLimit` 带 `limit` 和 `observed`，`WorkspaceLimit` 给出申请失败的阶段。工作台结果队列按实际容器与数据容量计量，超额沿用 `ResourceLimit` 和 `evicted_results`。[T19 任务](../../mvp-plan.md#t19-查询-schema-与-where--select--sort)记录 AT09 和 AT11 查询子项的验收。[AT11 矩阵](../../mvp-plan.md#17-故障验收材料与证据)还包含输入、历史、操作记录及目录分页。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-queries --timeout-secs 60
```

该入口从普通 release 内核启动一台无窗口 QEMU，以只读专用 DATA 验证 QMP 键盘和 COM1 的共同查询样本。独立预期核对整数与空值排序、投影、201 项目录全局排序、错误阶段、无效管道无服务操作及原游标续页。工作台复验 1000 / 1001 行、超额后输入恢复与正常关机，精确 JSON 字节边界由宿主夹具覆盖。保留实际 PPM、键鼠重放比较、`t19-query-memory.json`、启动前后整盘 SHA-256 和独立 FAT 校验记录。

## T20 系统状态查询与 AT24

`xtask test --host` 通过共享 Shell、COM1 输入解码和工作台验证类型化状态、实时采样、磁盘与卷的身份区别、未知内存字段及离线首错详情。`inspect volume` 使用卷的诊断操作 ID 打开旧记录，状态查询本身不创建服务操作。[T20 查询契约](../../topics/operations-recovery.md#t20-状态与对象查询契约)

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-status --timeout-secs 60
```

入口用普通 release 内核启动两次无窗口 QEMU。健康只读盘核对正常状态、成功与失败详情及自然关机。第二张专用盘只在宿主制造 DATA BPB 损坏，guest 验证挂载失败仍可查询状态并打开原始记录，由宿主回收。分别保留实际 COM1 回复、工作台帧、适用帧的宿主重放、驱动与分配器日志和整盘摘要。健康只读盘另做独立 FAT 读盘。

## T21 写入失败与独立读盘

`xtask test --host` 核对覆盖中途的写入字节、一次挂载的扫描预算、最终 flush 的首错、目录代次和工作台详情。详情与失败回复共用原操作记录。目标状态来自文件同步阶段，持久化由最终设备 flush 确认。[T21 写入失败与目标状态契约](../../topics/operations-recovery.md#t21-写入失败与目标状态契约)

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-write-failures --timeout-secs 60
```

入口为四个无窗口场景分别准备专用 DATA。普通 release 内核在一个仅剩一簇的 FAT32 文件系统上创建复制目标。独立读取两份 FAT 和最后一簇的负载。其余三个场景使用 boot-test 内核，分别注入覆盖复制的第二组写入、文件同步和最终设备 flush 失败。每个场景核对立即回复、Details、COM1 原操作、目录刷新失败、关机和重启拒绝，以及仍可查询的离线卷。QEMU 由宿主回收，退出后再以只读方式核对目标、无关文件、FAT 结构和 DATA 外字节。

## T22 变更缺口、操作记录与启动身份

`xtask test --host` 验证第 256 条和第 257 条操作、长路径容量、阶段事件淘汰，以及电源原记录保留。操作清单和详情分配失败时返回 `ResourceLimit`。对合法同启动 ID，`OperationEvicted` 表示记录已离开缓冲区，`OperationUnavailable` 表示该编号从未分配。异启动 ID 返回 `ForeignBoot`。[T22 保留与恢复契约](../../topics/operations-recovery.md#t22-保留与恢复契约)

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-recovery --timeout-secs 60
```

首轮使用 boot-test 内核暂停工作台消费变更。COM1 经共享 Shell 执行 33 次真实写入，填满变更历史后恢复订阅，用独立预期核对重查目录和旧终端结果。随后填到第 257 条操作，对比保留范围和两端的淘汰提示。两次启动均要求 QMP 确认正常关机。第一次退出后独立读盘，第二次使用普通 release 内核只读打开同一 DATA，核对相同序号下新旧启动身份和整盘摘要。

## T23 块请求超时与 DMA 隔离

文件服务接管设备后，块请求等待失败先锁存首错并隔离 DMA。设备状态读回为零且 PCI bus master 已关闭时，直接丢弃未完成请求的 bounce 数据并释放队列，回到共享服务的离线诊断。复位未确认时保留请求、缓冲与队列，来宾受控停止。[T23 超时契约](../../topics/operations-recovery.md#t23-块请求超时与离线诊断契约)

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-device-timeout --timeout-secs 60
```

入口在同一只读任务专用 DATA 上执行两次 boot-test。两例均提交真实设备 flush，并隐藏完成观察以触发 HPET 时限。第一例确认复位后 DMA 计数归零，工作台接收等待期间送入的一个按键，随后完成系统状态查询。工作台与 COM1 查回同一首错，文件查询与正常电源请求被拒。第二例另隐藏复位确认，检查隔离资源仍保留及来宾终止。宿主回收两个进程后核对整盘摘要、FAT 内容和 DATA 外字节。

## T23 复制协作与状态查询

来宾复制在单一 FAT 挂载中按最大 4096 字节的块推进。每个检查点处理有界的工作台和 COM1 输入。`operations` 与 `inspect operation` 可查询原操作的阶段和已接受字节。文件区保留已提交的目录快照，新的磁盘与电源请求返回 `Busy`。复制终态回复仍使用提交时分配的 `command_id`，中途查询可能先收到回复。[T23 复制协作与查询契约](../../topics/operations-recovery.md#t23-复制协作与查询契约)

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-copy-progress --timeout-secs 60
```

入口在普通 release 内核上用工作台创建副本，再通过 COM1 显式覆盖。两次复制期间交叉核对图形和串口的真实查询、操作身份、目录代次和已接受字节，并查验忙碌请求未获得操作 ID。正常关机后独立读回两个文件，比较全部字节、FAT 结构及 DATA 外区域。M4 的固定负载输入延迟由 AT18 单独测量。

该入口还从来宾截图读取复制条填充宽度，检查复制字节推进及终态撤下活动条。`--workbench-transfers` 检查同一控件在文件区成功详情和中断覆盖失败详情中的像素，并用原操作记录及独立 FAT 读盘核对两种终态。宿主渲染测试覆盖最小布局、未知总长、空文件、全量接受后仍在写回及优先显示输入错误。

## T23 GPT / FAT 故障查询

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-storage-faults --timeout-secs 60
```

入口使用普通 release 内核与只读引导盘，对三张任务专用 DATA 副本分别改动 GPT 主表 CRC、主备表 CRC 及 FAT 主备 BPB 扇区大小。GPT 两例按只读导出，避免固件启动时写回 GPT。可写宿主块设备另验证 GPT 降级的写入门禁。FAT 例按可写导出，核对服务的离线门禁。工作台与 COM1 必须兑现相同只读或离线策略，保留原挂载错误并继续响应诊断。有效备份例正常关机后独立校验 FAT 路径和字节，离线两例由宿主回收。三盘均比较运行前后的整盘 SHA-256，GPT 两例另以原盘和精确补丁验证故障制作范围。[T23 故障查询契约](../../topics/operations-recovery.md#t23-gpt--fat-故障后查询契约)
