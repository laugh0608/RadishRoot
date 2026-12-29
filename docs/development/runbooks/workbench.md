---
maintenance: living
---

# 图形工作台与交互复验

先核对[环境要求](../environment.md)、[授权与隔离](../../governance/agent-collaboration.md#系统与虚拟机操作)。以下命令按场景选用，启动数和时限用于估算，运行结论见[验收记录](../../records/README.md)。

## T10 双面板工作台入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask run --serial
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-only
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask ui --host --disk <专用镜像副本>
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask ui --host --disk <专用镜像副本> --gui
```

`--workbench-only` 复用完整套件同一三例：图形创建 / 冲突 / 原始字节读取、FileSync 单次失败 / 部分修改 / 离线、201 项真实目录跨页。生成 4 张引导 / 源盘和 3 张 DATA 副本，单 VM 60 秒；可写盘仅为本批专用 DATA 副本。默认盘仍只读，写入被真实拒绝。`check-fat.sh prepare` 按同一合成材料清单逐项预置，重复材料标签由工具分配唯一输出名；guest 退出后按路径、字节、只读摘要及 DATA 外不变独立复核。不代表完整基础套件或 M1 通过。

T10 的共享 `kernel::workbench::View` 从固定 `/data` 列表起步，提供显式刷新 / 下一页、本页行选择 / 滚动、图形行编辑、最近结果与操作详情。T14 将固定列表扩展为当前目录导航。Panels 在终端铺满、文件区铺满和双面板间切换，小屏保持单面板。终端复用 Shell / Editor，文件区直接发 FileService 请求。T11 增加自动联动，当前列表按变更重新查询，终端历史仍保留原快照。详情 Drawer 可关闭、独立滚动。解析错误没有伪造操作 ID，过期游标和记录淘汰保留真实错误。

终端输入最多 4096 个 UTF-8 字节，路径栏与操作对话框最多 1024 字节。超限整行拒绝，Enter / Esc 清除。宿主窗口失焦或输入重置会取消未提交草稿并重置按键和按钮。结果保留最多 16 条且保守计量不超过 512 KiB，展示最多 512 行 / 64 KiB。显示截断不改原始类型与字节。非 ASCII 使用 `?` 并说明字形限制，Bytes 同时保留 hex，不能推断文件损坏。

`ui --host --disk` 仅读取明确给出的普通 GPT / FAT 镜像，调用同一 FatBackend；不列宿主真实目录、不写源镜像。无 `--disk` 仍为 T07 校验页。实际 guest 输入与服务执行步骤以 `RR:T10:STEP` 记录，宿主在相同只读镜像及 boot_id 上回放并逐像素比较；可写案例只声明独立像素 / 类型结果 / 磁盘验证，不宣称做过可写宿主像素回放。`RR:T10:REPLY` / `DETAIL` 使用已有类型投影，独立期望校验成功、错误阶段和同操作 ID。

macOS 窗口使用任务目录内的唯一 bundle 身份；QEMU 副本与原件摘要相同，`-L` 显式指向锁定固件目录，不修改 Homebrew。SDL 原生鼠标绝对坐标转为共享输入事件；关闭窗口退出，超时回收。GUI / VM 按当前批额度执行；结果及 Cocoa 修饰键补验限制见[验收记录 §2.22](../../records/acceptance/m1.md#222-t10-双面板工作台验收)。

## T11 自动刷新与原操作联动入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --link-only
```

`--link-only` 与其他分组互斥，复用完整套件同一四例：图形创建 / 冲突 / 原历史、201 项目录中新文件的自动跨页查找、FileSync 失败后的自动列表错误、串口创建到图形列表 / 原操作详情的联动。生成 5 张引导 / 源盘及 4 张 DATA 副本，均为任务普通文件；单 VM 60 秒，结束后独立 FAT / DATA 外检查。不发送 Refresh 动作冒充自动联动，不代表完整基础套件或 AT05 / M1 通过。

`workbench::observe_changes` 只检查有界服务变更历史，按启动 / 卷 / 代次订阅。T11 初版从固定 `/data` 的子项事件触发，T14 扩展到当前目录。目标跨页时每轮只读一页，页数上限按服务扫描上限除以每页容量向上取整，T16 的 4096 / 200 项配置最多查询 21 页。命令和详情优先，草稿不被刷新清空。代次变化合并并最多重启 4 次，超过显式停止。事件缺口重查第一页并显示原因。原列表读取错误保留真实阶段和原因，避免再次 Offline 查询覆盖它。

文件区显示刷新状态与原变更操作来源。点击文件区底部的 `Details`，或将焦点移到该状态行后按 Enter，打开对应操作。列表查询有独立 ID。点击普通文件行选中条目，在该行按 Enter 打开预览。终端历史保持类型与字节快照，详情按所选原 ID 查询，淘汰 / 异启动显式报错。`RR:T11:PAGE` / `ITEM` 记录实际页、来源和 UTF-8 名称 hex，配合原 `FRAME` / `REPLY` / `DETAIL` 及独立磁盘预期核验。

T11 外部命令与 T09 共用同一有界串口输送入口，逐字发送、等待实际接收、消费 socket 输出防止回压；输入完成和 T09 场景终态由明确类型区分。宿主与 guest 仍用相同 View；只读路径继续按实际步骤回放逐像素比较，可写联动案例仅声明真实帧、类型结果与独立磁盘事实。实际结果和未覆盖项见[验收记录 §2.23](../../records/acceptance/m1.md#223-t11-自动刷新与操作联动验收)。

## T13 M1 自动演示入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask demo
```

按 [T13 首轮契约](../../topics/installation-lifecycle.md#t13-首轮实施契约)运行两次无窗口 QEMU，使用普通 release 内核、一个只读引导盘和同一份独立 DATA 副本。首启可写，QMP 驱动 guest 键鼠完成创建、自动列表、原操作详情、冲突与正常关机；中间独立读盘；次启只读，校验原内容和旧操作引用被拒后正常关机。QMP 帧、串口、独立 FAT 材料、盘、进程退出状态和工具输出保存在当次 `target/xtask-*`。每次启动上限为 `min(--timeout-secs, 60)` 秒，其他子进程沿用 `--timeout-secs`。入口成功返回 0，行为或数据错误返回 1，参数错误返回 2，进程超时返回 124。自动演示与人工 GUI 和完整 M1 验收分别记录。

自动入口在同两次启动中继续执行 [T18 文件工作流](#t18-自动演示与独立读盘)。Cocoa 人工入口仍按下文的 T13 两窗清单运行。同步失败对照沿用 `test --vm --power-cases t12-volume-fail`，使用单独 DATA 和 boot-test 注入。

## T13 AT06 命令等价入口

```bash
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --host --shell-equivalence
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --shell-equivalence --timeout-secs 60
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-equivalence --timeout-secs 60
```

按 [AT06 命令等价契约](../../topics/installation-lifecycle.md#t13-at06-命令等价复验)运行。宿主入口保留输入和宿主轨迹；VM 入口先验宿主，再跑一次无窗口 QEMU，使用 boot-test、只读引导盘和一张可写 DATA 副本。AT06 串口每批最多发送 8 字节，收到整批确认再继续。逐字节回执、同序的结构化回复、整行丢弃、写入副作用和设备停止都须通过。guest 退出后核对独立 FAT 读盘和 DATA 外字节。原始轨迹、串口输入、负对照和盘保存在当次 `target/xtask-*`。此入口单独确认运行额度，覆盖宿主与串口 guest；图形入口证据与全套 VM 结果分别记录。

`--workbench-equivalence` 单独启动一次无窗口 QEMU，用 QMP 键盘事件驱动 guest 的图形终端。从 guest 解码记录重建相同的命令字节，比较宿主回复并核对图形端额外的三次只读查询。保存初始、超限、Enter 清空及下一条命令恢复共四帧及其输入记录，退出后使用同一套独立读盘检查。额度单独确认，运行无需实体键鼠。

## T13 AT07 工作台交互入口

```bash
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-layout --timeout-secs 60
```

按 [AT07 工作台复验契约](../../topics/installation-lifecycle.md#t13-at07-工作台交互复验) 单次启动无窗口 QEMU。使用一张只读专用盘，采集双面板、终端铺满、操作详情、文件区铺满、键盘刷新和恢复双面板六帧。QMP 发送鼠标和 Tab / Enter 事件，guest 核对实际接收与焦点。核对只读错误及同一操作的详情，使用 guest 输入记录在宿主重放并逐像素对照，再独立核对关键像素、stride 和格式。启动前后比较整盘摘要。额度单独确认，运行无需实体键鼠。

[A2 早期 AT07 记录](../../records/acceptance/candidate-a.md#280-候选-a-a2-工作台动作入口与前置拒绝复验)验证了 Tab / Enter 打开 Export、目标对话框和卷外输入的服务前拒绝。该次运行早于类型化改造，DATA 只读。改造后的新建、冲突、取消、显式覆盖和独立 FAT / JSON 读回由[可写主路径](diagnostics.md#a2-工作台导出专项)单独验证，见[来宾记录](../../records/acceptance/candidate-a.md#a2-可写来宾与独立读盘)。四组失败与边界场景见[失败展示与恢复](diagnostics.md#a2-失败展示与恢复)。

## T13 M1 空闲输入与内存测量入口

```bash
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --m1-measure --timeout-secs 60
```

按 [M1 空闲测量契约](../../topics/installation-lifecycle.md#t13-m1-空闲输入与内存测量) 启动一次无窗口 QEMU，使用一张只读专用盘。测量模式在 guest 的 PS/2 接收路径和 framebuffer 写入完成处取同一 HPET 时钟，通过输入长度及帧代次配对 100 个样本。保留第 99 与 100 次输入的画面，独立检查输入行发生变化，并对照宿主重放。原始串口、输入记录、截图与 `m1-measurement.json` 保存在当次 `target/xtask-*`。报告记录 P95、主机负载及各内存统计口径。真实运行额度单独确认。

## T13 Cocoa 人工演示入口与清单

窗口、专用盘和运行额度获准后，在 macOS 固定验收宿主执行下列命令。使用原有 QEMU 与固件，任务目录为每次启动创建独立 Cocoa bundle 和 UEFI VARS。`--timeout-secs` 默认为 120 秒，窗口每次最多 600 秒，示例将每次窗口限为 300 秒。超时返回 124 并回收任务进程。关闭窗口或退出 QEMU 会按实际退出原因判定。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask demo --gui --timeout-secs 300
```

使用实体键盘与鼠标。guest 键盘为 US 布局，关闭 Caps Lock，双引号用 Shift 加单引号键，冒号用 Shift 加分号键。检查点提示写在宿主运行日志，每个检查点等待 `Recorded` 后再继续，取帧期间保持指针静止并留在工作区。提交了错误命令、跳过检查点或误关窗口时，记录实际现象并保留当次目录。QMP 采集窗口帧和退出事件，并负责次窗唯一一次命令前缀预填。

| 阶段 | 操作与人工判据 |
| --- | --- |
| 首启与创建 | 确认 1024 × 768 双面板、文字可读且输入区有焦点。键入 `write /data/hello.txt "hello RadishRoot"` 并按 Enter。文件区自动出现并选中新文件。记下成功写入 ID 的冒号及其后序号，例如 `:3`。 |
| 创建详情与焦点 | 点击文件区底部的 `Details` 状态行。核对详情 ID 与写入结果一致，等待取帧。按 Tab 一次，确认详情的 `Up` 获得可见焦点。取帧后按 Shift+Tab 回到 `Close`，释放 Shift，再按 Enter，确认详情关闭、焦点回到输入区。 |
| 冲突与关机 | 再次输入完整命令 `write /data/hello.txt "hello RadishRoot"`。核对 `AlreadyExists`，点击终端的 `Details`，确认失败阶段和原拒绝 ID。取帧后按 Esc，输入 `shutdown`。等待 guest 退出及宿主独立读盘，校验通过后编排会打开第二个窗口。 |
| 同盘再启动 | 在第二个窗口确认输入区有焦点，必要时按 Esc 回到输入区。输入 `ls /data`，等待取帧。再输入 `cat /data/hello.txt`，核对 `hello RadishRoot`。等待 `Recorded demo-explain-prefilled`，此时输入栏已显示 `explain` 和首窗的 32 位启动 ID。只追加首窗成功写入的冒号和序号，例如 `:3`，再按 Enter。确认 `ForeignBoot` 并等待取帧，然后输入 `shutdown`。 |

每次执行记录候选、操作者是否使用实体键鼠、实际命令与观察、两个启动 ID、操作 ID、检查点帧和独立读盘报告。原始串口、QMP、`.steps` 输入记录和 `workbench-screen-report.json` 随盘保存在当次 `target/xtask-*`。机器断言在首窗复核鼠标释放、详情焦点与键盘关闭，在两窗复核键盘释放、对应的 Shift 组合、正常退出和真实盘字节。次窗按预填检查点分开核对宿主前缀与实体键盘后缀，重建提交内容并对照首窗完整 ID。人工检查记录原生窗口中的可读性、焦点表现和输入来源。AT06 等价、完整 AT07 及资源测量分别登记。

## T14 目录导航入口

`xtask test --host` 通过共享终端和工作台输入事件运行目录导航回归。宿主夹具使用锁定 `fatfs` 在合成块设备上格式化并预置子目录。验证 `cd` / `pwd`、当前目录下 `ls` 与分页、路径拒绝后的状态、鼠标选中与 `Open`、键盘 Enter、路径栏、`Parent`、失败详情及 `To terminal` 草稿保留。服务和工作台仍用同一只读目录查询。子目录变更刷新按 [T14 实施契约](../../topics/storage-files.md#t14-实施契约与验证方案)处理当前目录与 FAT 路径别名。

既有 `--shell-only` 帮助回归识别新增命令，`--workbench-layout` 焦点回归经过路径栏、`To terminal` 和文件区详情。

## T14 目录创建与删除入口

`xtask test --host` 还用预置 FAT 夹具核对 `mkdir`、`rm` 和文件区的 `New folder`、`Delete`。验证创建与删除、冲突、越卷、只读、根目录、非空目录、写回故障、取消、输入重置、过期引用和进入已删目录的上级。宿主确认测试向同一视图投递键鼠事件，并核对后台草稿、服务操作数和代次。T14 真实 QEMU 交互及正常关机后独立 FAT 读盘按 [T14 实施契约](../../topics/storage-files.md#t14-实施契约与验证方案)验收。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-directories
```

该入口使用未开启 `boot-test` 的 release 内核，运行两次限时 60 秒的无窗口 QEMU。首启在专用可写 DATA 盘上经 QMP 驱动 guest 键鼠，核对路径栏、上级导航、两侧独立目录和显式同步、创建、删除、失败详情，以及确认框打开时背景草稿、焦点和列表代次。两次启动都要求 QMP `guest-shutdown` 与进程自然退出。首启退出后独立核对目录、保留文件字节、取消与拒绝结果、FAT 结构和 DATA 外字节。次启只读打开同盘，核对保留内容、只读拒绝和整盘摘要。此入口覆盖 T14 对应的 AT08 子项。

## T15 重命名、复制与覆盖入口

`mv <source> <destination>` 和文件区 `Rename` 通过 `Request::Rename` 复用同一校验与真实 FAT 写回。`cp` 与文件区 `Copy` 使用同一普通文件复制请求。终端的 `renamed`、`copied` 回复带源路径和目标引用，复制另带字节数与是否覆盖。`explain` 保留已解析的两端路径、复制总字节和写回结果，完成截断时结构化副作用含 `target_truncated`。

`xtask test --host` 用合成 FAT 核对同目录与跨目录重命名、二进制分块复制、空文件、大小写及短名别名、目标字节、只读、取消、过期引用、失败阶段及列表刷新。覆盖故障注入在首个 4 KiB 写入之后拒绝下一次写入，要求目标已截断、已写字节 4096、无持久化确认且保留首错。真实 QEMU 证据按[T15 实施契约](../../topics/storage-files.md#t15-实施契约与验证方案)取得。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-transfers
```

三次无窗口启动各限 60 秒。普通 release 内核先运行可写路径，再只读重开同一专用 DATA 盘。QMP 驱动 guest 键鼠，核对终端和文件区的复制、跨目录重命名、显式覆盖、取消和输入隔离。两次均要求 `guest-shutdown` 与 QEMU 自然退出。可写盘退出后用 mtools 和 dosfstools 核对完整路径、原始字节、FAT 结构及 DATA 外区域，只读重开前后比对整盘摘要。

独立 `boot-test` 启动在另一张 DATA 盘注入覆盖中途写入失败，核对截断、已写字节、首错、原操作 ID 及关机拒绝。宿主回收故障进程后只读观察 FAT，保留目标读取和 `fsck.fat -n` 的实际结果。这一路径覆盖 T15 对应的 AT12 故障子项，正常关机证据由前两次启动提供。

## T16 预览与目录分页入口

`preview <path>`、文件区 `Preview`（窄窗为 `View`）及在选中普通文件时按 Enter，复用同一只读服务。结构化结果的 `kind` 为 `preview`，`encoding` 给出 `Text`、`Binary` 或 `InvalidUtf8`，`length` 和 `truncated` 记录样本字节数和截断状态。`text` 保留可展示的原 UTF-8 前缀，无法文本预览时为 `null`。`cat` 保留原始字节读取。文件区点击行负责选择，操作详情由 `Details` 打开。文件预览用 Up / Down 滚动，聚焦预览控件时 Home / End 跳至首尾，Esc 关闭并保留终端草稿。

`ls --next` 和文件区 `Next` 使用服务返回的 200 项分页游标。`xtask test --host` 在合成 FAT 上核对 200 / 201 项、过期拒绝、两个显示占位相同的 UTF-8 文件、64 KiB 边界、非法编码、二进制、缺字显示与草稿保留。真实 QEMU 入口如下。

同一分页入口还会在首页把滚动条拖至中段、末行和顶部，在轨道外松键，再在新建目录对话框外重复拖动。逐帧核对首个可见行、选中行、焦点、草稿字节数和滑块像素；最后通过 Tab 和 Enter 激活 Next 并打开第 201 项。宿主测试另覆盖输入重置、目录刷新中止拖动，以及恰好装下一屏时的行点击。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-previews --timeout-secs 60
```

入口使用普通 release 内核、1 次无窗口启动、1 张引导盘和 1 张专用只读 DATA 副本。QMP 键鼠驱动两个面板，串口终端补充输入原始 UTF-8 文件名。验收逐项核对文件区与 `ls` 两页的原始名称和顺序、预览结构化结果及操作 ID，并按实际输入重放 guest 帧。QMP 确认正常关机且 QEMU 自然退出后，使用独立 FAT 工具读回 201 个文件并比较前后整盘摘要。运行报告、测试盘、输入轨迹、屏幕帧和读盘结果在本次 `target/xtask-*/` 下。见[T16 实施契约](../../topics/storage-files.md#t16-实施契约与验证方案)。

## T17 双会话历史、表格与堆峰值入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-history --timeout-secs 60
```

入口使用普通 release 内核、1440 × 900 显示和专用只读 DATA，顺序启动两次无窗口 QEMU。首次从 COM1 和 QMP 键盘各提交 100 条不同的 4096 字节命令，再执行满长 `history`。第二次单独读回串口快照，并在两个入口核对重复清屏、目录续页和原操作。两次都要求正常关机并核对整盘摘要，最后独立读回 FAT 的 201 个文件。每份串口日志限 2 MiB。

长行通过实际回看、退格和输入改写后缀。宿主按字节核对保存的原文和序号，并对照实际屏幕上的截断文字、滚动和旧快照。堆峰值取自分配器自本次启动以来的最高已分配量，与创建快照前的峰值及创建后的存活量一起记入 `t17-memory.json`。输入历史物理帧单独计量。AT06 的同输入串口和图形复验继续使用[命令等价入口](#t13-at06-命令等价入口)。

## T18 结果定位宿主验证

`xtask test --host` 使用合成 FAT 盘，从共享工作台的鼠标或 Tab、方向键和 Enter 进入 `Locate`。定位查询复用 FileService 的目录分页，目录结果选取行内原始引用，修改回复选取目标引用。验证包含第 201 项、只读卷、缺字同形名称、FAT 短名、代次变化和删后同路径重建。跨页命中前保留文件区原页，定位失败可区分找不到对象、引用过期及服务错误。实际工作流、同盘重启及独立读盘的门槛见 [T18 结果定位契约](../../topics/workbench-terminal.md#t18-结果定位契约)。

## T18 自动演示与独立读盘

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask demo --timeout-secs 60
```

自动 demo 在专用 DATA 的 `archive` 内预置 200 个具名文件，并在启动前用独立工具核对。首启经真实 QEMU 图形键鼠完成 T13 的写入与冲突检查，再由文件区新建 `work`，用终端复制、改名。从改名回复定位到第 201 项，预览其正文，从文件区和终端查回同一笔改名。草稿 `pwd` 仍可提交。选回原复制结果，分别在旧路径消失和同路径同内容重建时核对屏幕提示。点击 `To terminal` 后通过相对路径删除临时副本。

两次启动都要求正常关机。首启退出后用 mtools 核对两个目录、203 个文件及精确字节，运行 `fsck.fat -n` 并比较 DATA 外字节。次启只读打开同一盘，核对留存目录、旧操作的 `ForeignBoot` 和已删文件的 `NotFound`。在终端输出中按实际字形找到并点击第二条记录，定位后再由原终端游标续页，核对末页及预览正文。校验同时使用结构化回复、焦点与选区、实际 PPM 字形和重启前后的整盘摘要。[T18 结果定位契约](../../topics/workbench-terminal.md#t18-结果定位契约)

## T25 AT17 资源循环与压力验证

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-resource-cycles --timeout-secs 60
```

正常循环使用普通 release 内核和一张专用可写 DATA。串口连续 100 轮执行 `cp source.bin clone.bin`、`cat clone.bin`、`rm clone.bin`。513 字节的合成源跨过扇区边界。每轮在复制和删除后分别等待工作台完成目录刷新，验证命令结果、副本的全部十六进制字节、两次目录代次和对应的操作编号。每轮恰有五笔服务操作，两次额外的 List 均来自目录刷新。256 条历史均为循环操作后，从第 53 轮起，同位置比较删除后堆用量；整段对照已分配物理帧字节。末轮再核对操作记录的保留范围、淘汰数和终态。

三个 QMP 采样点分别位于初始挂载后、末次删除后，以及其后两次空闲报告之后。验证可写 DATA 的累计读、写和 flush 次数在循环中均有增长、在空闲窗口内相同。正常关机后独立比对唯一源文件、完整 FAT 和分区外字节。逐轮证据与块设备计数位于本次循环启动目录的 `at17-cycles.json`、`at17-block-io.json`。

同一入口另用两个只读 boot-test 场景复核分配失败和事件队列溢出，再用普通内核运行两次[大目录、长输出与双会话历史压力](#t17-双会话历史表格与堆峰值入口)。五次启动各自保留串口、输入和退出证据，首个失败使入口返回非零。

## T25 AT18 空闲与复制期输入测量

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-input-latency --timeout-secs 60
```

两次无窗口启动共用 boot-test 内核、可写 DATA 和 6 MiB + 17 字节的 `source.bin`。第二次由 COM1 执行 `cp source.bin clone.bin`。两组均通过 QMP 交替注入 100 次 a / b 按下与释放，用来宾 HPET 将每次按下配对至显示该字符的帧。复制组从首次观察到已接受字节后开始，每个样本必须属于同一未完成操作，且目录仍为原代次，采样区间内进度必须增长。第 99、100 次输入的截图独立核对输入行、源文件名及复制组的进度标签。

每组在当次 `target/xtask-*` 下输出 `at18-idle.json` 或 `at18-copy.json`，保留全部样本和主机负载。各自按最近秩取第 95 个值，阈值为 150 ms。两次关机均核对 QMP 的来宾退出原因；空闲轮对照整盘摘要，复制轮独立核对 FAT、两个文件的全部内容和 DATA 分区外字节。
