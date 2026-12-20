# 开发规范

沿用 Radish 系列的中文协作、明确类型、单维护者串行开发、单一正式来源与按风险验证。工程复杂度以真实问题为依据，不以文件、crate、测试或文档数量衡量完成度。

## 1. 日常推进与工程结构

先核对工作区，再读[当前状态](../status/current.md)和任务对应的[MVP 规划](../mvp-plan.md)。每轮优先完成可以复验的一条行为路径，交接写清启动入口、当前画面 / 能力、证据和下一项任务。

当前 Cargo workspace 包含 kernel、xtask 与复用共享视图的 host-runner；kernel / platform、system-core / services、shell / ui、host-runner、xtask 按职责演进。开始时可用少量 crate 内模块承载这些边界；出现不同目标依赖、独立测试或稳定复用价值时再拆 crate，不为架构图机械建空目录。

共享核心以 no_std + alloc 为基线；宿主窗口库和 std 后端只在 host-runner / 测试工具中。UI 调用类型化服务，服务通过明确存储边界访问 FAT；文件语义不在不同入口重复实现。

## 2. 代码与资源

- 使用清楚的领域命名、早返回、浅调用层和结构化错误；优先标准库 / 核心库与现有能力，不预建万能 manager、factory、插件或事件总线。
- 沿用现有分层与配置入口，不用字符串标记、隐式全局状态或动态技巧替代明确类型；共享接口 / 格式变化同时复核生产者、消费者、示例、测试及版本 / 兼容语义。
- FileEntry、VolumeInfo、MemoryStats、OperationRecord 等具体类型承担真实职责；公共投影不反过来抹平类型。
- 单文件接近 1000 行时评估职责，原则上不超过 1500 行；按同域职责拆分，不机械切片或增加无意义转发。
- 所有外部输入、地址与长度、整数运算、IO、超时、资源配额和格式边界显式验证。不能用空值或默认成功掩盖损坏。
- unsafe 局限于必要硬件 / 内存边界，注明安全前提、指针来源、物理 / 虚拟映射、对齐、别名、生命周期、并发与释放责任。
- 中断只采集事件；耗时服务在主循环按有界步骤推进。DMA 超时后先确认设备停止访问，不能按普通函数超时释放缓冲区。
- 日常可恢复错误返回 Result；panic 用于无法继续的内部错误并留下串口诊断，不跨 FFI 或回调边界失控展开。
- 新 fallback 必须有触发条件、可观察状态与停止线；不悄悄改写数据、降低持久化或隐藏原始失败。
- 时间用单调时钟表达阶段顺序；跨重启身份包含 boot_id，不能把时钟值当持久唯一 ID。

## 3. 依赖、工具链与版本

引入依赖前说明用途、替代方案、精确版本候选、no_std 特性、上游维护与许可；先实际验证再冻结。Git 依赖固定 commit，提交 Cargo.lock 和 rust-toolchain.toml；不得默认跟随主分支。更新 lockfile、联网下载和修改全局工具链按实际授权执行。

文档基线使用本文所属文档版本；MVP `v0.1` 表示产品能力目标。正式发行沿用家族日历版本 `vYY.M.RELEASE`，开发渠道可附 dev / test；首次工程落地时设计单一产品版本来源，再由构建同步 manifests / 镜像，不在仅文档阶段生成虚假发行标识。协议、磁盘格式、事件 schema 与产品版本分别管理；日历版本变化不替代兼容设计。

固定 QEMU、带版本机器名、OVMF、引导协议和镜像配置；实际支持范围按验证矩阵声明。宿主模拟器不是第二个产品平台。默认不以本机加速模式取代已选 TCG 验收基线。

## 4. 构建入口与检查

构建、镜像、运行、demo、host / VM 测试与安装验证通过同一 xtask 编排；shell 包装不另实现规则。每个入口随真实能力建立，说明参数、资源、时限、输出与错误码，不提供返回成功的空检查。

仓库治理保留独立真实入口 `python3 scripts/check-repo.py`，只依赖 Python 3.10+ 标准库；回归用 `python3 -B -m unittest discover -s scripts/tests -v`。它不运行 Rust 或 VM。未来迁入 xtask 时保留单一实现，不在 Python 与 Rust 中复制两套政策。检查范围及限制见[仓库治理](../governance/repository-governance.md)。

开发工具环境使用 [tools/debian-image/Dockerfile](../../tools/debian-image/Dockerfile) 构建，由容器内的 build-image.sh 核对固定来源并安装工具；脚本不是宿主安装入口，也不是产品制盘 / 运行入口。构建参数、包清单与验收方法统一见[开发环境清单第 2.6 节](environment.md)。后续 xtask 若使用此工具环境，应调用同一配方，不复制包版本与安装逻辑。仓库治理检查只检查这些文件的文本规范，不自动构建镜像或验收工具行为。

| 改动 | 必要相关验证 |
| --- | --- |
| 文档 / 治理 | 本地链接、UTF-8 / LF / 末尾换行、根入口同步、范围 / T / AT 与依赖引用 |
| 领域服务 / 命令 | fmt / check、相关宿主测试、结构化结果与错误、no_std 编译 |
| UI / 输入 | 相同视图宿主复核、真实 QEMU 键盘 / 鼠标 / 焦点 / 状态 |
| 存储 / DMA / 电源 | 目标 guest、边界与失败注入、正常重启、宿主独立读盘 |
| 镜像 / 安装 | 独立副本、危险目标拒绝、读回校验、移除介质与干净 UEFI 启动 |
| 阶段候选 | 对应门槛和 demo；最终候选按全部 AT 及人工清单核对 |

Rust 工程已接入真实 fmt、check、test、clippy 与最终链接检查；只检查文档的工具不能继续被宣称覆盖 Rust。高价值测试验证行为、独立预期、边界和失败，不机械重写实现。低影响文案不要求无关全量测试；只有新变化、失败或未解决风险才扩大复验。

具体命令是否已存在只看实际文件和当前状态。自动化、CI 或脚本未创建时明确未建立，不列出虚假“通过”。文档检查包含未跟踪文件，普通 git diff 无法代表全部文件。

### T01 本地入口

在仓库根使用已安装的项目工具链执行；以下命令不会安装组件或联网解析 crate。nightly 日期由 rust-toolchain.toml 定义，示例对应当前配置；默认工具链与全局环境保持不变。

```sh
env RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask check
env RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --host
env RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask build --profile dev --fresh
env RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask build --profile release --fresh
```

`check` 分别运行宿主 / 裸机 check、clippy（拒绝警告）和 fmt 检查；`test --host` 运行 xtask、默认无 SDL 的 host-runner 和 kernel lib 的宿主测试目标，覆盖纯引导、内存、PCI、DMA、块接口、GPT、FAT 字节流与名称、ACPI、时钟 / 等待、队列、计量、Surface / 输入 / 共享视图、文件服务与内置命令契约（不运行硬件入口或打开窗口）。`build` 实际链接并检查 ELF；这些入口均不执行 guest。`--fresh` 在本次独占目录构建并关闭增量；不带该参数时复用 target/kernel 编译缓存，但仍检查本次返回的产物。尚未实现的命令返回 2。

首次进入 Cargo 的编译发生在 xtask 启动前，应先按上述方式选择工具链；xtask 随后验证自身编译器身份、项目工具链来源与外部配置，不修改 shell、rustup override 或全局默认。当前宿主进程管理使用 Unix 进程组，目标宿主为 macOS / Linux，Windows 不在 T01 支持范围。系统需有 git、shasum 和 /bin/kill；Python 独立复核及 CI 辅助使用标准库，CI 辅助脚本需 Python 3.11+。

每次实际执行在忽略的 target/xtask-<pid>-<时间戳>-<进程序号>/（既有记录无进程序号，早期 T01 记录为 target/t01-*；进程序号防止相同墙钟时间戳碰撞） 保存 steps.txt 与分步 stdout / stderr。xtask 子进程默认上限 120 秒，可加 `--timeout-secs 1..3600`；超时停止自己的进程组并回收直接子进程，返回 124；前置 / 构建 / 校验失败返回 1，参数错误返回 2。错误输出指向日志；不能将失败目录中的半成品当作成功产物。独立验收材料保存在 evidence/，其路径和候选身份记录于环境清单。

CI 的 install 步骤才允许从官方源安装 TOML 指定的工具链，并按 Cargo.lock 执行 `cargo fetch --locked`；本地不运行它。verify 步骤复用上述四个入口；本地验证结果不能替代 Ubuntu runner 的实际 Actions 结果。

### T02 镜像与串口入口

已授权的首次依赖准备使用 `cargo +nightly-2026-10-13 fetch --locked`，Limine 资产准备使用 `python3 scripts/fetch-boot-assets.py --download`；这些操作联网，日常 xtask 不自动下载、安装或更新。资产存在时脚本只校验精确哈希，冲突文件不覆盖。本次 Cargo 缓存隔离在 work/cargo-home；复用本机验收环境时为所有命令显式加 `CARGO_HOME="$PWD/work/cargo-home"`，无需修改全局配置。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask image
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask run --serial
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm
```

`image` 在新目录构建 release ELF，调用锁定的既有 Debian 工具镜像产生 1 GiB GPT / FAT32 开发盘，输出真实路径。容器禁用网络、只读根、无新增 capabilities，仅挂本次输入 / 输出普通目录，`--pull=never`；工具镜像缺失即失败。工具脚本只由 xtask 编排，参数来自 manifest，不提供第二套独立制盘入口。

T27 用同一制盘流程冻结并核验[开发镜像](environment.md#265-t27-开发镜像候选与覆盖审查)。自 T28 起，制盘脚本还从成盘 ESP 逐件读回并比较许可材料，宿主核对容器计算的整盘 SHA-256。需要独立产物目录时使用[发行打包入口](#t28-发行打包与单盘启动)。

`run --serial` 创建镜像并完成一次无窗口 UEFI 启动、只读 GPT / DATA 探测、T08 真实服务根目录读取、T09 串口控制台初始化、T06 循环进展及 T10 工作台首帧 / 静止验证，串口保存到本次 boot-*/serial.log。`test --vm` 对正常镜像启动 10 次，再使用独立 boot-test 构建校验 4 个 T02、3 个 T03、7 个 T04、7 个 T05、7 个 T08、7 个 T09、8 个 T06、9 个 T07、3 个 T10、4 个 T11 和 8 次 T12 电源启动；共 77 次启动、68 张引导 / 源盘及 37 张数据副本，逻辑容量均为 1 GiB，实际稀疏占用另记。T04 覆盖写入 / flush、同盘重新启动读回、单 GPT 损坏降级、双损坏拒绝、有效副本冲突拒绝、请求超时隔离及缺少 flush 能力拒绝。`test --vm --storage-only` 复用同一存储用例实现，只运行 7 个 T04 用例，生成 8 张引导 / 源盘与 4 张数据副本；日志明确未执行 T02 / T03 独立回归，不能冒充完整套件。完整套件按资源授权运行，普通 CI 不自动执行 VM。

每次复制全新 VARS；固定 TCG、pc-q35-11.1、qemu64、1 vCPU / 512 MiB、VGA、modern VirtIO-blk，无网络，自动套件无 GUI，保留 -no-reboot。普通启动盘只读；双盘存储 / 服务 / 工作台用例由固件从只读 virtio-scsi / scsi-hd 引导，内核仅操作唯一 VirtIO-blk DATA 盘。t04-write、T05 / T08 / T09 写入及同步失败、T10 写入及失败、T11 四例和 T12 除只读例外的场景，均只打开各自专用 DATA 副本的写权限，使用 cache=writeback、aio=threads、无 snapshot；T06 timeout、T10 分页及 T12 只读同步等场景保持 DATA 只读。所有同盘重开用例与 T12 两进程重启链均按各自契约复用原 DATA，不能替换为新盘。所有盘均为任务普通文件，不挂宿主物理盘。固件路径从 QEMU 实体 prefix/share/qemu 派生并核对哈希；实际 VM 环境是 Homebrew macOS，其他安装布局未验证。

单次无窗口 QEMU 限时为 `min(--timeout-secs, 60)` 秒。除要求来宾自行关机或重启的用例外，宿主按模式观察终态、串口稳定或实际图形交互 / 静止证据后停止自己的进程组并回收，再严格校验序列。T06 独立用例等待 T06 READY / FAIL 或更早失败；正常 / T07 路径通过 QMP 等待首帧、指定交互和静止状态，T06 READY 仅是中间证据。T02–T05 独立用例保留原有终态；T08 / T09 独立用例在完成服务 / 终端断言与设备停止后以对应 READY 结束，预期业务失败仍必须有 Failed 操作和原始原因，T02 / T03 READY 只是中间阶段。T12 成功例必须有精确 guest 原因及 code=0 自然退出，失败例由宿主在保留错误证据后停止，详见[电源入口](#t12-正常同步与电源入口)。其他路径提前退出、无终态、非预期错误或事实不符均失败；超时返回 124。普通路径的宿主终止、致命错误后的 cli / hlt 或单纯重新打开同盘，都不代表正常电源验收。没有 UART 或 CPU 无进展时由宿主超时报告。

正常请求需真实 used token 与响应状态成功，flush 单独确认；停止时确认设备 status=0、关闭 bus master 后释放 queue。请求以 HPET 经过时间限制为 2 秒、复位为 100 毫秒，另保留请求 2000000 次、复位 100000 次独立保险；先达到次数上限时报 PollBudgetExhausted，时钟故障另报 Clock，不混称真实超时。配置一致性仍限 64 次。超时用例实际发布请求再隐藏完成观察，保留全部 DMA 与原始缓冲、拒绝释放 / 复用后 halt；不声称制造了设备物理延迟。缺 flush 用例是明确标记的能力拒绝注入；不声称 QEMU 实际未提供该能力。

写入用例在 DATA 尾部 4096 字节合成区域执行对齐与跨扇区写入并 flush；guest 退出后宿主按独立期望比较整盘，确认 ESP / GPT 及所有非目标字节不变，然后重新启动同一盘只读复核。各次构建、工具身份、命令、PID、镜像摘要、串口、VARS 与失败材料留在 target/xtask-*；后台子进程及容器结束即回收，复制证据不复制大盘。T04 不提供 FAT 文件语义、正常电源流程、GUI 或安装。

### T05 FAT 持久化与独立读取入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --fat-only
```

`--fat-only` 复用完整 suite 中同一 T05 编排，生成 8 张引导 / 源盘与 6 张 DATA 副本，执行 7 次启动：写入、同盘只读重开、只读拒绝、文件目录项写回失败、卷 FSInfo 写回失败、最终设备 flush 失败、损坏 FAT 拒绝。单次仍为 60 秒上限；不得与其他 VM 分组同时使用，分组成功不代表整套 `test --vm` 通过。默认 `run --serial` 完成 T04 只读探测后，由 T08 服务只读查询 DATA，再进入 T06 / T07 循环；自动写入验收仅由 boot-test 白名单调用。

DATA 挂载只经 GPT 验证的 Partition；字节流每次最多操作一个扇区内的字节，不增加缓存。首次 IO 错误锁存并拒绝后续设备访问，避免 File / FileSystem 的 Drop 自动重试隐藏错误。每次挂载最多 100000 次流操作（含 seek），用完明确失败，这是防止异常遍历的次数边界，不是实时超时或未来文件服务的长期配额。成功顺序为文件显式 flush、释放目录句柄、卷 flush、显式 unmount、最终设备 flush；只读挂载无脏写入，流 flush 是无写入动作且不会发设备请求。具体名称限制见 [T05 实施契约](../mvp-plan.md#t05-本批实施契约)。

预置材料由 mtools 写入本次副本；guest 写入后，宿主先结束并 wait QEMU，再通过 `tools/boot/check-fat.sh` 调用固定 mtools / dosfstools。磁盘以只读 bind 挂入无网络工具容器，`mdir -b -s` 核对精确名称，`mcopy` 提取到 ASCII 案例文件名，避免宿主路径规范化混淆 `é` 与 `e` + combining acute；比较长度、字节、SHA-256，分区副本仅运行 `fsck.fat -n`。原磁盘不挂载写入、不修复；DATA 外字节与源盘逐块比较。工具容器限制 1 CPU / 256 MiB / 64 PID，结束按唯一名称回收。

文件 / 卷写回失败是流入口的显式单次写失败注入，后续尝试由首错锁存拒绝；最终 flush 失败将该次 VirtIO 请求类型改为 unsupported，核对真实设备负响应及 Flush 阶段。两者不冒充物理设备损坏。失败副本仍独立观察，记录零长文件、未引用簇、脏标记或过期 FSInfo；文件可读不能推翻先前失败，也不能宣称持久化已确认。无正常关机、重启命令或断电事务保证。

### T06 异常、时钟与循环入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --runtime-only
```

实施与失败契约统一见 [T06 实施契约与验证方案](../mvp-plan.md#t06-实施契约与验证方案)。`--runtime-only` 与其他分组互斥，复用全套同一用例函数，执行 1 次正常循环和 8 个独立用例，生成 9 张引导 / 源盘与 1 张只读 timeout DATA 副本。分组不包含 T02–T05 独立回归；T06 原始九类通过证据来自其最终 39 次套件；T07 后正常路径同时验证图形首帧，既有 T06 独立用例不变。

固定平台使用经 ACPI 表与共享 MMIO 映射校验的 64 位 HPET，period 实测 10000000 fs；PIC / PIT IRQ0 仅唤醒主循环，显式关闭并读回本地 APIC enable 位，不支持 x2APIC。IRQ 只更新原子 tick / pending 并 EOI，不分配、打印或调用文件服务。64 项 FIFO 满时拒绝新事件并计数，主循环每轮最多处理 16 项；内存统计分别报告 Usable 帧与堆范围，未知部分不计为空闲，堆不能重复加入帧分配总数。

早期 IDT 保护启动路径；最终 GDT / TSS / IDT 为 double fault 配置静态 16 KiB IST 和 4 KiB guard。致命异常、panic 与分配失败使用最多 2048 字节、每字节最多 100000 次发送轮询的紧急串口，禁止堆分配、普通锁与析构展开。page fault / double fault / OOM 通过真实机制注入；普通非法名称拒绝后仍处理合法事件。时钟停止、缺失、倒退与不一致不静默 fallback；已提交请求失败原地隔离 DMA，不退出被设备引用的栈帧。

实际结果、首次 IRQ 失败修复、独立 ELF / 磁盘 / 坏日志对照及资源统计见[环境清单第 2.17 节](environment.md#217-t06-异常时钟与事件循环验收)。仅启用已批准的 x86_64 0.15.5 中断 ABI 特性，无新增包、下载、工具链或 lockfile 变化。后续新依赖或新增资源仍按任务授权，不把本轮额度延伸到 T07。

### T07 图形与输入入口

T07 默认启动在只读存储探测后建立 framebuffer 后台页、PS/2 Set 2 键盘与三字节鼠标，进入同一事件循环。T07 输入 / 显示校验页由专用 `t07-input-check` 保留完整基础回归；默认图形界面已切换到 T10 共享工作台。内建 ASCII 字体、焦点、容量拒绝和 InputReset 有可见状态；初始化失败保留串口阶段 / 端口原因，不能出现 T07 READY。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask ui --host
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask ui --host --gui
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --graphics-only
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --graphics-cases t07-input-overflow,t07-redraw
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask run --gui
```

`ui --host` 无窗口生成同视图 PPM 与状态；`--gui` 显式链接固定本机 SDL 兼容层并打开真实窗口，macOS 应用包仅在本次输出目录生成。Esc 清空输入，关闭窗口退出；失焦清除解码器与按键 / 按钮状态。GUI 单次限 600 秒，首次 host 构建单次限 600 秒；总资源仍遵循 current 预算。SDL 路径仅覆盖已确认 macOS 宿主；默认无 SDL 的 check / test 可进入 CI，不把缺失 GUI 环境当通过。

`--graphics-only` 共 10 次启动：默认 T10 工作台交互、T07 专用完整输入校验和 8 个独立注入 / 边界用例；`--graphics-cases` 只接受同一列表中的逗号分隔名称，拒绝未知 / 重复项，不创建额外正常盘，不代表全套完成。`test --vm` 包含 10 次正常、既有 29 个独立 T02–T06 用例、9 个 T07 用例、7 个 T08 用例、7 个 T09 用例、3 个 T10 用例、4 个 T11 用例和 T12 七类电源场景的 8 次启动，共 77 次。QMP 使用任务私有 Unix socket、结构化 JSON、3 秒回复 / 64 KiB 上限；每例仍限 60 秒。实际接收计数决定注入进度，不能把发送数当硬件接收数。

真实 PPM 检查角点、色序、字形行、裁剪与光标，并与同状态宿主像素比较；被破坏的实际截图必须拒绝。初始化 READY 不能替代交互终态，静止后的两次观测应保持帧代次不变。Cocoa 入口关闭全局抓取，等待真实窗口键盘释放、左键释放和激活后保存证据；宿主结束 QEMU 仍不算 guest 正常关机。生成目录保留串口、状态、QMP 往返、PPM、像素报告、盘和 VARS；精确候选与运行范围见 current。

### T08 类型化文件服务入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --service-only
```

`--service-only` 与其他 VM 分组互斥，复用完整套件中的七例：创建、同盘只读重开、只读拒绝、FileSync / VolumeSync / DeviceFlush 失败及损坏 FAT。生成 8 张引导 / 源盘和 6 张数据副本；单次 VM 限 60 秒。只验证此组不代表完整 77 次套件通过。实际结果和范围见[环境清单第 2.20 节](environment.md#220-t08-共享文件服务验收)。

生产入口为 `kernel::services::FileService`，真实后端为 `FatBackend`；`Request` / `Reply` 提供 list、分页 read 与 create-text。操作记录、错误、部分副作用、变更事件、启动 / 卷 / 代次绑定的引用均由同一服务生成。路径、上限和失败契约见 [T08](../mvp-plan.md#t08-实施契约与验证方案)。宿主替身仅在 cfg(test) 下存在。100000 次 Stream 调用预算可能先于满卷遍历结束，此时明确报 ResourceLimit / Budget 并离线，不能据此声称 NoSpace。

每次启动由 xtask 从 OS 随机源生成 16 字节非零身份，以 QEMU `fw_cfg` 只读项提供并保留 `boot-id.bin`；当前仅支持固定 q35 平台，身份缺失或非法即失败。默认 T04 探测后将仍活动的唯一 Driver 交给服务，输出 `LIVE owner=file-service`；独立存储用例仍执行设备停止 / DMA 释放核对。服务先读 DATA 根目录并保留实例，随后进入原有图形循环；T09 串口控制台共用该服务；图形终端和文件列表由 T10 复用该服务。

真实写入只有 file flush、volume flush、unmount 和最终设备 flush 全部成功才发布成功。服务失败注入在适配器入口执行一次写 / flush 拒绝，日志标注 `adapter-once`；这与 T05 最终 flush 的真实设备 unsupported 响应不同，不混称物理设备故障。首错后封锁后续 IO，记录创建、已确认负载字节和可能修改，并让服务离线；不删除半成品。mtools / dosfstools 与独立 Python GPT / FAT 读取在 guest 退出后检查内容、只读不变和 DATA 外不变；失败盘中的可读内容不代表持久化已确认。

### T09 内置命令与行输入入口

修改命令注册表时，同步复核[手写的 help 顺序清单](../../kernel/src/shell/tests/help-commands.txt)。宿主测试逐项比较注册表，串口测试独立核对首次帮助的全部命令名称与顺序，并比较从历史重新执行后的完整回复。清单包含 T20 的四项系统查询和 `inspect`，不从生产注册表自动生成。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --shell-only
```

`--shell-only` 与其他分组互斥。基础七例覆盖外部串口编辑 / 命令写入、同盘只读重开、只读拒绝、FileSync / VolumeSync / DeviceFlush 失败及损坏 FAT，另加一例 A1 `t09-diagnostic`，覆盖诊断导出、显式覆盖、关注操作、独立 JSON 与 FAT 校验。该组生成 9 张引导 / 源盘、7 张专用 DATA 副本；单 VM 60 秒。宿主逐字发送并等待实际接收确认，以防 UART 输入队列溢出；未确认不能当成已输入。文件只由 guest 的共享服务创建，宿主按独立预期读回。成功分组不代表完整 77 次 T32 基础 suite、A1 失败矩阵或 M1 通过。

T09 建立六个基础内置命令，T12 在同一 `kernel::shell::parser::COMMANDS` 增加 sync / reboot / shutdown，T14 增加 cd / pwd / mkdir / rm，T15 增加 mv / cp 并扩展 write。help 和所有入口共用该表。串口与图形终端共用 Command / Reply / Output、4096 字节行编辑器和历史环。每会话独占 101 个 4 KiB 页，保留 100 条完整输入。容量、提交时点与草稿回看见 [T17 输入契约](../mvp-plan.md#t17-命令行与输入历史契约)。引号、转义、分页和 ID 规则见 [T09 实施契约](../mvp-plan.md#t09-实施契约与验证方案)，电源扩展见 [T12 实施契约](../mvp-plan.md#t12-实施契约与验证方案)。`write` 默认创建，显式覆盖按 [T15 实施契约](../mvp-plan.md#t15-实施契约与验证方案)。`cat` 每次 4096 字节并报告 offset / eof，`ls --next` 使用服务校验过的游标。`operations` 与完整 ID 的 `explain` 查询同一记录，解析失败不伪造文件操作。记录缺失和事件淘汰明确返回。

T17 的 `history`、`clear` 均无参数。前者包含本次提交，COM1 顺序编码历史环，图形终端按预算先腾位再保存紧凑快照。后者发出一次 `cleared` 回复。图形清屏释放已有结果，并保留输入历史、目录游标与文件区详情。

工作台直接从类型回复排版表格。整数在单元格显示时才转为十进制，目录的空大小显示为横线。达到 512 行或 64 KiB 展示上限且仍有内容时，状态行注明触及的限额。终端输入区用 PageUp / PageDown 翻页，Up / Down 按钮每次滚动五行并将焦点交给输入区。详见 [T17 表格与滚动契约](../mvp-plan.md#t17-表格展示与滚动契约)。

默认启动在 T08 服务 Ready 后建立控制台，每轮最多接收 32 字节；COM1 读写保持单 BSP 所有权，UART 库保留的 LSR 接收错误会使当前行拒绝。正常行可用左右 / Home / End / Delete、上下历史、退格、Enter；Esc 等待最多 100 ms 区分方向序列后取消，Ctrl-C 立即取消。UTF-8 / 控制序列 / 容量损坏后只接受换行或 Ctrl-C 恢复，不执行残余文本。当前不提供 ANSI 终端兼容性、PTY 或外部程序。

默认 / T07 / T09 VM 的串口改用权限 0700 任务目录内的 Unix 字符 socket，路径记为 `console_private_socket`，所有输出仍保存到 serial.log。`RR:CONSOLE:REPLY` 为转义 JSON 展示投影，保留数值、布尔、空值、文件引用、原始 bytes hex / 可解码文本，以及完整操作错误与副作用；不能把未知编码解释成文件损坏。串口编辑帧记录插入的 Unicode 标量或编辑动作及光标位置，回看时发出替换后的整行。输入确认和拒绝使用独立 CONSOLE 帧，文件内容中的换行不会伪造验收记录。

既有 `run --serial` 仍在默认服务 / 图形首帧和静止检查完成后自动结束，`--shell-only` 则由宿主完成外部命令后结束；没有新增常驻终端窗口。图形终端、输出滚动与双面板的接入见 T10。真实结果、宿主 / guest 逐字段等价性、负对照和资源见[环境清单第 2.21 节](environment.md#221-t09-最小终端与操作记录验收)。

### T10 双面板工作台入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask run --serial
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-only
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask ui --host --disk <专用镜像副本>
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask ui --host --disk <专用镜像副本> --gui
```

`--workbench-only` 复用完整套件同一三例：图形创建 / 冲突 / 原始字节读取、FileSync 单次失败 / 部分修改 / 离线、201 项真实目录跨页。生成 4 张引导 / 源盘和 3 张 DATA 副本，单 VM 60 秒；可写盘仅为本批专用 DATA 副本。默认盘仍只读，写入被真实拒绝。`check-fat.sh prepare` 按同一合成材料清单逐项预置，重复材料标签由工具分配唯一输出名；guest 退出后按路径、字节、只读摘要及 DATA 外不变独立复核。不代表完整 77 次套件或 M1 通过。

T10 的共享 `kernel::workbench::View` 从固定 `/data` 列表起步，提供显式刷新 / 下一页、本页行选择 / 滚动、图形行编辑、最近结果与操作详情。T14 将固定列表扩展为当前目录导航。Panels 在终端铺满、文件区铺满和双面板间切换，小屏保持单面板。终端复用 Shell / Editor，文件区直接发 FileService 请求。T11 增加自动联动，当前列表按变更重新查询，终端历史仍保留原快照。详情 Drawer 可关闭、独立滚动。解析错误没有伪造操作 ID，过期游标和记录淘汰保留真实错误。

终端输入最多 4096 个 UTF-8 字节，路径栏与操作对话框最多 1024 字节。超限整行拒绝，Enter / Esc 清除。宿主窗口失焦或输入重置会取消未提交草稿并重置按键和按钮。结果保留最多 16 条且保守计量不超过 512 KiB，展示最多 512 行 / 64 KiB。显示截断不改原始类型与字节。非 ASCII 使用 `?` 并说明字形限制，Bytes 同时保留 hex，不能推断文件损坏。

`ui --host --disk` 仅读取明确给出的普通 GPT / FAT 镜像，调用同一 FatBackend；不列宿主真实目录、不写源镜像。无 `--disk` 仍为 T07 校验页。实际 guest 输入与服务执行步骤以 `RR:T10:STEP` 记录，宿主在相同只读镜像及 boot_id 上回放并逐像素比较；可写案例只声明独立像素 / 类型结果 / 磁盘验证，不宣称做过可写宿主像素回放。`RR:T10:REPLY` / `DETAIL` 使用已有类型投影，独立期望校验成功、错误阶段和同操作 ID。

macOS 窗口使用任务目录内的唯一 bundle 身份；QEMU 副本与原件摘要相同，`-L` 显式指向锁定固件目录，不修改 Homebrew。SDL 原生鼠标绝对坐标转为共享输入事件；关闭窗口退出，超时回收。GUI / VM 按当前批额度执行；结果及 Cocoa 修饰键补验限制见[环境清单第 2.22 节](environment.md#222-t10-双面板工作台验收)。

### T11 自动刷新与原操作联动入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --link-only
```

`--link-only` 与其他分组互斥，复用完整套件同一四例：图形创建 / 冲突 / 原历史、201 项目录中新文件的自动跨页查找、FileSync 失败后的自动列表错误、串口创建到图形列表 / 原操作详情的联动。生成 5 张引导 / 源盘及 4 张 DATA 副本，均为任务普通文件；单 VM 60 秒，结束后独立 FAT / DATA 外检查。不发送 Refresh 动作冒充自动联动，不代表完整 77 次套件或 AT05 / M1 通过。

`workbench::observe_changes` 只检查有界服务变更历史，按启动 / 卷 / 代次订阅。T11 初版从固定 `/data` 的子项事件触发，T14 扩展到当前目录。目标跨页时每轮只读一页，页数上限按服务扫描上限除以每页容量向上取整，T16 的 4096 / 200 项配置最多查询 21 页。命令和详情优先，草稿不被刷新清空。代次变化合并并最多重启 4 次，超过显式停止。事件缺口重查第一页并显示原因。原列表读取错误保留真实阶段和原因，避免再次 Offline 查询覆盖它。

文件区显示刷新状态与原变更操作来源。点击文件区底部的 `Details`，或将焦点移到该状态行后按 Enter，打开对应操作。列表查询有独立 ID。点击普通文件行选中条目，在该行按 Enter 打开预览。终端历史保持类型与字节快照，详情按所选原 ID 查询，淘汰 / 异启动显式报错。`RR:T11:PAGE` / `ITEM` 记录实际页、来源和 UTF-8 名称 hex，配合原 `FRAME` / `REPLY` / `DETAIL` 及独立磁盘预期核验。

T11 外部命令与 T09 共用同一有界串口输送入口，逐字发送、等待实际接收、消费 socket 输出防止回压；输入完成和 T09 场景终态由明确类型区分。宿主与 guest 仍用相同 View；只读路径继续按实际步骤回放逐像素比较，可写联动案例仅声明真实帧、类型结果与独立磁盘事实。实际结果和未覆盖项见[环境清单第 2.23 节](environment.md#223-t11-自动刷新与操作联动验收)。

### T12 正常同步与电源入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --power-only
```

`--power-cases CASE,...` 只从同一七例白名单选择，拒绝未知 / 重复名称并复用相同编排；结果明确标为子集。`--power-only` 与其他分组互斥，复用完整套件的七类场景、8 次 QEMU 进程：显式 sync 后继续写入、正常 shutdown、guest reset 后同盘读回并 shutdown、VolumeSync / DeviceFlush 失败、平台拒绝及只读同步。生成 9 张引导 / 源盘和 7 张 DATA 副本，均为 1 GiB 稀疏普通文件，单进程最多 60 秒。失败例由宿主停止，成功例必须由 guest 请求自然退出；受控 reboot 的两个进程分别记账。不据此宣称完整 77 次、完整 AT14、安装或 M1 通过。

Shell 命令表是九命令的唯一来源，`sync` / `reboot` / `shutdown` 不接受参数；图形和串口经同一 FileService 请求。单 BSP 独占服务先停写 / Drain，再挂载并同步卷、显式 unmount、取得真实设备 flush 响应；没有跨请求文件句柄或异步写缓存。只读 sync 也真实 flush 设备，不写扇区。成功 sync 恢复写入，电源准备后继续停写；后续修改明确 ShuttingDown，同步本身不发布文件 ChangeEvent。操作记录在电源状态存续期间保留，诊断请求仍按有限容量淘汰其他记录。

电源准备输出为 `power-prepared` / `power_completed=false`，不表示关机已经成功。共享工作台显示 live power 状态及原始错误，终端历史保持准备时快照；explain 查询同一原操作的后续阶段。平台确认固定 FADT / ICH9 端口后，经 Quiesce 确认设备 reset=0、关闭 bus master、回收 DMA，再记录 Requested 并执行一次寄存器请求；寄存器请求后仍运行超过 500 ms 时转为 PowerNotTaken，保留诊断界面。同步、设备停止或平台失败阻断正常电源，没有自动重试或强制关机入口。

`RR:T12:PREPARED` / `STOP` / `REQUEST` 分别记录真实同步边界、设备安全停止和平台请求；独立校验要求顺序及操作 ID 一致。QMP 必须提供 guest=true 且 reason 精确匹配的 SHUTDOWN 事件，进程须自然退出为 0；缺失、重复、host 请求或错误原因均失败。保留 `-no-reboot` 将 guest reset 变为可观察退出，然后编排自动重新打开同一 DATA 副本，以 OS 随机源发放新 boot_id；这是两个进程的受控重启链，不是同进程连续重启。新 boot_id 不依赖时钟或原镜像固定身份。

`--power-only` / `--power-cases` 验证专用电源路径，T13 的 [`demo`](#t13-m1-自动演示入口) 复用自然退出识别和同盘重开。`run --serial` 在首帧 / 静止检查后由宿主结束，`run --gui` 在短交互 / 静止检查后由宿主结束。完整 Cocoa 演示使用 [`demo --gui`](#t13-cocoa-人工演示入口与清单)。宿主 `ui --host --disk` 只共用只读服务与视图。

失败注入仅限 boot-test：卷 / flush 在既有同步适配器明确单次失败，平台例明确拒绝能力，不冒充物理故障。所有盘在 guest 退出后以独立 mtools / dosfstools 只读核对精确路径 / 字节 / 结构及 DATA 外不变；可写场景不宣称宿主像素回放。真实验收结果、候选和资源以 current 指向的报告为准。

### T13 M1 自动演示入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask demo
```

按 [T13 首轮契约](../mvp-plan.md#t13-首轮实施契约)运行两次无窗口 QEMU，使用普通 release 内核、一个只读引导盘和同一份独立 DATA 副本。首启可写，QMP 驱动 guest 键鼠完成创建、自动列表、原操作详情、冲突与正常关机；中间独立读盘；次启只读，校验原内容和旧操作引用被拒后正常关机。QMP 帧、串口、独立 FAT 材料、盘、进程退出状态和工具输出保存在当次 `target/xtask-*`。每次启动上限为 `min(--timeout-secs, 60)` 秒，其他子进程沿用 `--timeout-secs`。入口成功返回 0，行为或数据错误返回 1，参数错误返回 2，进程超时返回 124。自动演示与人工 GUI 和完整 M1 验收分别记录。

自动入口在同两次启动中继续执行 [T18 文件工作流](#t18-自动演示与独立读盘)。Cocoa 人工入口仍按下文的 T13 两窗清单运行。同步失败对照沿用 `test --vm --power-cases t12-volume-fail`，使用单独 DATA 和 boot-test 注入。

### T13 AT06 命令等价入口

```bash
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --host --shell-equivalence
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --shell-equivalence --timeout-secs 60
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-equivalence --timeout-secs 60
```

按 [AT06 命令等价契约](../mvp-plan.md#t13-at06-命令等价复验)运行。宿主入口保留输入和宿主轨迹；VM 入口先验宿主，再跑一次无窗口 QEMU，使用 boot-test、只读引导盘和一张可写 DATA 副本。AT06 串口每批最多发送 8 字节，收到整批确认再继续。逐字节回执、同序的结构化回复、整行丢弃、写入副作用和设备停止都须通过。guest 退出后核对独立 FAT 读盘和 DATA 外字节。原始轨迹、串口输入、负对照和盘保存在当次 `target/xtask-*`。此入口单独确认运行额度，覆盖宿主与串口 guest；图形入口证据与全套 VM 结果分别记录。

`--workbench-equivalence` 单独启动一次无窗口 QEMU，用 QMP 键盘事件驱动 guest 的图形终端。从 guest 解码记录重建相同的命令字节，比较宿主回复并核对图形端额外的三次只读查询。保存初始、超限、Enter 清空及下一条命令恢复共四帧及其输入记录，退出后使用同一套独立读盘检查。额度单独确认，运行无需实体键鼠。

### T13 AT07 工作台交互入口

```bash
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-layout --timeout-secs 60
```

按 [AT07 工作台复验契约](../mvp-plan.md#t13-at07-工作台交互复验) 单次启动无窗口 QEMU。使用一张只读专用盘，采集双面板、终端铺满、操作详情、文件区铺满、键盘刷新和恢复双面板六帧。QMP 发送鼠标和 Tab / Enter 事件，guest 核对实际接收与焦点。核对只读错误及同一操作的详情，使用 guest 输入记录在宿主重放并逐像素对照，再独立核对关键像素、stride 和格式。启动前后比较整盘摘要。额度单独确认，运行无需实体键鼠。

候选 A A2 另以 `xtask test --vm --workbench-layout --timeout-secs 600` 验证 `Export` / `DiagnosticExport` 入口、Tab / Enter、路径对话框与卷外路径前置拒绝。完整写回、结构化回复核对和独立 FAT / JSON 读回仍按 [ADR 0004](../adr/0004-diagnostic-workbench-action-candidate-a2.md) 待补。

### T13 M1 空闲输入与内存测量入口

```bash
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --m1-measure --timeout-secs 60
```

按 [M1 空闲测量契约](../mvp-plan.md#t13-m1-空闲输入与内存测量) 启动一次无窗口 QEMU，使用一张只读专用盘。测量模式在 guest 的 PS/2 接收路径和 framebuffer 写入完成处取同一 HPET 时钟，通过输入长度及帧代次配对 100 个样本。保留第 99 与 100 次输入的画面，独立检查输入行发生变化，并对照宿主重放。原始串口、输入记录、截图与 `m1-measurement.json` 保存在当次 `target/xtask-*`。报告记录 P95、主机负载及各内存统计口径。真实运行额度单独确认。

### T13 Cocoa 人工演示入口与清单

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

### T14 目录导航入口

`xtask test --host` 通过共享终端和工作台输入事件运行目录导航回归。宿主夹具使用锁定 `fatfs` 在合成块设备上格式化并预置子目录。验证 `cd` / `pwd`、当前目录下 `ls` 与分页、路径拒绝后的状态、鼠标选中与 `Open`、键盘 Enter、路径栏、`Parent`、失败详情及 `To terminal` 草稿保留。服务和工作台仍用同一只读目录查询。子目录变更刷新按 [T14 实施契约](../mvp-plan.md#t14-实施契约与验证方案)处理当前目录与 FAT 路径别名。

既有 `--shell-only` 帮助回归识别新增命令，`--workbench-layout` 焦点回归经过路径栏、`To terminal` 和文件区详情。

### T14 目录创建与删除入口

`xtask test --host` 还用预置 FAT 夹具核对 `mkdir`、`rm` 和文件区的 `New folder`、`Delete`。验证创建与删除、冲突、越卷、只读、根目录、非空目录、写回故障、取消、输入重置、过期引用和进入已删目录的上级。宿主确认测试向同一视图投递键鼠事件，并核对后台草稿、服务操作数和代次。T14 真实 QEMU 交互及正常关机后独立 FAT 读盘按 [T14 实施契约](../mvp-plan.md#t14-实施契约与验证方案)验收。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-directories
```

该入口使用未开启 `boot-test` 的 release 内核，运行两次限时 60 秒的无窗口 QEMU。首启在专用可写 DATA 盘上经 QMP 驱动 guest 键鼠，核对路径栏、上级导航、两侧独立目录和显式同步、创建、删除、失败详情，以及确认框打开时背景草稿、焦点和列表代次。两次启动都要求 QMP `guest-shutdown` 与进程自然退出。首启退出后独立核对目录、保留文件字节、取消与拒绝结果、FAT 结构和 DATA 外字节。次启只读打开同盘，核对保留内容、只读拒绝和整盘摘要。此入口覆盖 T14 对应的 AT08 子项。

### T15 重命名、复制与覆盖入口

`mv <source> <destination>` 和文件区 `Rename` 通过 `Request::Rename` 复用同一校验与真实 FAT 写回。`cp` 与文件区 `Copy` 使用同一普通文件复制请求。终端的 `renamed`、`copied` 回复带源路径和目标引用，复制另带字节数与是否覆盖。`explain` 保留已解析的两端路径、复制总字节和写回结果，完成截断时结构化副作用含 `target_truncated`。

`xtask test --host` 用合成 FAT 核对同目录与跨目录重命名、二进制分块复制、空文件、大小写及短名别名、目标字节、只读、取消、过期引用、失败阶段及列表刷新。覆盖故障注入在首个 4 KiB 写入之后拒绝下一次写入，要求目标已截断、已写字节 4096、无持久化确认且保留首错。真实 QEMU 证据按[T15 实施契约](../mvp-plan.md#t15-实施契约与验证方案)取得。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-transfers
```

三次无窗口启动各限 60 秒。普通 release 内核先运行可写路径，再只读重开同一专用 DATA 盘。QMP 驱动 guest 键鼠，核对终端和文件区的复制、跨目录重命名、显式覆盖、取消和输入隔离。两次均要求 `guest-shutdown` 与 QEMU 自然退出。可写盘退出后用 mtools 和 dosfstools 核对完整路径、原始字节、FAT 结构及 DATA 外区域，只读重开前后比对整盘摘要。

独立 `boot-test` 启动在另一张 DATA 盘注入覆盖中途写入失败，核对截断、已写字节、首错、原操作 ID 及关机拒绝。宿主回收故障进程后只读观察 FAT，保留目标读取和 `fsck.fat -n` 的实际结果。这一路径覆盖 T15 对应的 AT12 故障子项，正常关机证据由前两次启动提供。

### T16 预览与目录分页入口

`preview <path>`、文件区 `Preview`（窄窗为 `View`）及在选中普通文件时按 Enter，复用同一只读服务。结构化结果的 `kind` 为 `preview`，`encoding` 给出 `Text`、`Binary` 或 `InvalidUtf8`，`length` 和 `truncated` 记录样本字节数和截断状态。`text` 保留可展示的原 UTF-8 前缀，无法文本预览时为 `null`。`cat` 保留原始字节读取。文件区点击行负责选择，操作详情由 `Details` 打开。文件预览用 Up / Down 滚动，聚焦预览控件时 Home / End 跳至首尾，Esc 关闭并保留终端草稿。

`ls --next` 和文件区 `Next` 使用服务返回的 200 项分页游标。`xtask test --host` 在合成 FAT 上核对 200 / 201 项、过期拒绝、两个显示占位相同的 UTF-8 文件、64 KiB 边界、非法编码、二进制、缺字显示与草稿保留。真实 QEMU 入口如下。

同一分页入口还会在首页把滚动条拖至中段、末行和顶部，在轨道外松键，再在新建目录对话框外重复拖动。逐帧核对首个可见行、选中行、焦点、草稿字节数和滑块像素；最后通过 Tab 和 Enter 激活 Next 并打开第 201 项。宿主测试另覆盖输入重置、目录刷新中止拖动，以及恰好装下一屏时的行点击。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-previews --timeout-secs 60
```

入口使用普通 release 内核、1 次无窗口启动、1 张引导盘和 1 张专用只读 DATA 副本。QMP 键鼠驱动两个面板，串口终端补充输入原始 UTF-8 文件名。验收逐项核对文件区与 `ls` 两页的原始名称和顺序、预览结构化结果及操作 ID，并按实际输入重放 guest 帧。QMP 确认正常关机且 QEMU 自然退出后，使用独立 FAT 工具读回 201 个文件并比较前后整盘摘要。运行报告、测试盘、输入轨迹、屏幕帧和读盘结果在本次 `target/xtask-*/` 下。见[T16 实施契约](../mvp-plan.md#t16-实施契约与验证方案)。

### T17 双会话历史、表格与堆峰值入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-history --timeout-secs 60
```

入口使用普通 release 内核、1440 × 900 显示和专用只读 DATA，顺序启动两次无窗口 QEMU。首次从 COM1 和 QMP 键盘各提交 100 条不同的 4096 字节命令，再执行满长 `history`。第二次单独读回串口快照，并在两个入口核对重复清屏、目录续页和原操作。两次都要求正常关机并核对整盘摘要，最后独立读回 FAT 的 201 个文件。每份串口日志限 2 MiB。

长行通过实际回看、退格和输入改写后缀。宿主按字节核对保存的原文和序号，并对照实际屏幕上的截断文字、滚动和旧快照。堆峰值取自分配器自本次启动以来的最高已分配量，与创建快照前的峰值及创建后的存活量一起记入 `t17-memory.json`。输入历史物理帧单独计量。AT06 的同输入串口和图形复验继续使用[命令等价入口](#t13-at06-命令等价入口)。

### T18 结果定位宿主验证

`xtask test --host` 使用合成 FAT 盘，从共享工作台的鼠标或 Tab、方向键和 Enter 进入 `Locate`。定位查询复用 FileService 的目录分页，目录结果选取行内原始引用，修改回复选取目标引用。验证包含第 201 项、只读卷、缺字同形名称、FAT 短名、代次变化和删后同路径重建。跨页命中前保留文件区原页，定位失败可区分找不到对象、引用过期及服务错误。实际工作流、同盘重启及独立读盘的门槛见 [T18 结果定位契约](../mvp-plan.md#t18-结果定位契约)。

### T18 自动演示与独立读盘

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask demo --timeout-secs 60
```

自动 demo 在专用 DATA 的 `archive` 内预置 200 个具名文件，并在启动前用独立工具核对。首启经真实 QEMU 图形键鼠完成 T13 的写入与冲突检查，再由文件区新建 `work`，用终端复制、改名。从改名回复定位到第 201 项，预览其正文，从文件区和终端查回同一笔改名。草稿 `pwd` 仍可提交。选回原复制结果，分别在旧路径消失和同路径同内容重建时核对屏幕提示。点击 `To terminal` 后通过相对路径删除临时副本。

两次启动都要求正常关机。首启退出后用 mtools 核对两个目录、203 个文件及精确字节，运行 `fsck.fat -n` 并比较 DATA 外字节。次启只读打开同一盘，核对留存目录、旧操作的 `ForeignBoot` 和已删文件的 `NotFound`。在终端输出中按实际字形找到并点击第二条记录，定位后再由原终端游标续页，核对末页及预览正文。校验同时使用结构化回复、焦点与选区、实际 PPM 字形和重启前后的整盘摘要。[T18 结果定位契约](../mvp-plan.md#t18-结果定位契约)

### T19 共享查询预检与执行

查询源在 `shell::parser::COMMANDS` 中显式登记。管道首段支持 `ls [path]`、`help` 及 T20 状态源，后段支持 `where`、`select` 和 `sort`。`select` 可选列由上一段的 schema 决定，当前最宽的 `volumes` 为 9 列。该段最多 18 个词元，包含动词、列名和未加引号的逗号。其他段最多 8 个词元，整行限 4096 个 UTF-8 字节。共享 Shell 从终端当前目录解析路径，逐段绑定字段和字面量。普通 `ls`、`ls --next` 与独立修改命令沿用各自的行为。[T19 查询管道契约](../mvp-plan.md#t19-查询管道契约)

`xtask test --host` 通过共享 Shell、串口输入和工作台提交命令。阶段校验失败时，`error.kind="query"`，`stage` 从 1 起算，并返回 `code` 和 `token`。`Syntax` 与 `InvalidPath` 另含 `cause`。例如 `ls | select name | sort size_bytes` 在第 3 段返回 `UnknownField` 和 `size_bytes`。宿主分别核对计划中的列、比较符和字面量，以及实际后端调用计数、原操作序号和待续页游标。

成功的类型化查询输出 `kind="table"`，有序 `schema` 和 `records` 共用列序。`RowLimit` 和 `ByteLimit` 带 `limit` 和 `observed`，`WorkspaceLimit` 给出申请失败的阶段。工作台结果队列按实际容器与数据容量计量，超额沿用 `ResourceLimit` 和 `evicted_results`。[T19 任务](../mvp-plan.md#t19-查询-schema-与-where--select--sort)记录 AT09 和 AT11 查询子项的验收。[AT11 矩阵](../mvp-plan.md#17-故障验收材料与证据)还包含输入、历史、操作记录及目录分页。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-queries --timeout-secs 60
```

该入口从普通 release 内核启动一台无窗口 QEMU，以只读专用 DATA 验证 QMP 键盘和 COM1 的共同查询样本。独立预期核对整数与空值排序、投影、201 项目录全局排序、错误阶段、无效管道无服务操作及原游标续页。工作台复验 1000 / 1001 行、超额后输入恢复与正常关机，精确 JSON 字节边界由宿主夹具覆盖。保留实际 PPM、键鼠重放比较、`t19-query-memory.json`、启动前后整盘 SHA-256 和独立 FAT 校验记录。

### T20 系统状态查询与 AT24

`xtask test --host` 通过共享 Shell、COM1 输入解码和工作台验证类型化状态、实时采样、磁盘与卷的身份区别、未知内存字段及离线首错详情。`inspect volume` 使用卷的诊断操作 ID 打开旧记录，状态查询本身不创建服务操作。[T20 查询契约](../mvp-plan.md#t20-状态与对象查询契约)

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-status --timeout-secs 60
```

入口用普通 release 内核启动两次无窗口 QEMU。健康只读盘核对正常状态、成功与失败详情及自然关机。第二张专用盘只在宿主制造 DATA BPB 损坏，guest 验证挂载失败仍可查询状态并打开原始记录，由宿主回收。分别保留实际 COM1 回复、工作台帧、适用帧的宿主重放、驱动与分配器日志和整盘摘要。健康只读盘另做独立 FAT 读盘。

### T21 写入失败与独立读盘

`xtask test --host` 核对覆盖中途的写入字节、一次挂载的扫描预算、最终 flush 的首错、目录代次和工作台详情。详情与失败回复共用原操作记录。目标状态来自文件同步阶段，持久化由最终设备 flush 确认。[T21 写入失败与目标状态契约](../mvp-plan.md#t21-写入失败与目标状态契约)

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-write-failures --timeout-secs 60
```

入口为四个无窗口场景分别准备专用 DATA。普通 release 内核在一个仅剩一簇的 FAT32 文件系统上创建复制目标。独立读取两份 FAT 和最后一簇的负载。其余三个场景使用 boot-test 内核，分别注入覆盖复制的第二组写入、文件同步和最终设备 flush 失败。每个场景核对立即回复、Details、COM1 原操作、目录刷新失败、关机和重启拒绝，以及仍可查询的离线卷。QEMU 由宿主回收，退出后再以只读方式核对目标、无关文件、FAT 结构和 DATA 外字节。

### T22 变更缺口、操作记录与启动身份

`xtask test --host` 验证第 256 条和第 257 条操作、长路径容量、阶段事件淘汰，以及电源原记录保留。操作清单和详情分配失败时返回 `ResourceLimit`。对合法同启动 ID，`OperationEvicted` 表示记录已离开缓冲区，`OperationUnavailable` 表示该编号从未分配。异启动 ID 返回 `ForeignBoot`。[T22 保留与恢复契约](../mvp-plan.md#t22-保留与恢复契约)

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-recovery --timeout-secs 60
```

首轮使用 boot-test 内核暂停工作台消费变更。COM1 经共享 Shell 执行 33 次真实写入，填满变更历史后恢复订阅，用独立预期核对重查目录和旧终端结果。随后填到第 257 条操作，对比保留范围和两端的淘汰提示。两次启动均要求 QMP 确认正常关机。第一次退出后独立读盘，第二次使用普通 release 内核只读打开同一 DATA，核对相同序号下新旧启动身份和整盘摘要。

### T23 块请求超时与 DMA 隔离

文件服务接管设备后，块请求等待失败先锁存首错并隔离 DMA。设备状态读回为零且 PCI bus master 已关闭时，直接丢弃未完成请求的 bounce 数据并释放队列，回到共享服务的离线诊断。复位未确认时保留请求、缓冲与队列，来宾受控停止。[T23 超时契约](../mvp-plan.md#t23-块请求超时与离线诊断契约)

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-device-timeout --timeout-secs 60
```

入口在同一只读任务专用 DATA 上执行两次 boot-test。两例均提交真实设备 flush，并隐藏完成观察以触发 HPET 时限。第一例确认复位后 DMA 计数归零，工作台接收等待期间送入的一个按键，随后完成系统状态查询。工作台与 COM1 查回同一首错，文件查询与正常电源请求被拒。第二例另隐藏复位确认，检查隔离资源仍保留及来宾终止。宿主回收两个进程后核对整盘摘要、FAT 内容和 DATA 外字节。

### T23 复制协作与状态查询

来宾复制在单一 FAT 挂载中按最大 4096 字节的块推进。每个检查点处理有界的工作台和 COM1 输入。`operations` 与 `inspect operation` 可查询原操作的阶段和已接受字节。文件区保留已提交的目录快照，新的磁盘与电源请求返回 `Busy`。复制终态回复仍使用提交时分配的 `command_id`，中途查询可能先收到回复。[T23 复制协作与查询契约](../mvp-plan.md#t23-复制协作与查询契约)

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-copy-progress --timeout-secs 60
```

入口在普通 release 内核上用工作台创建副本，再通过 COM1 显式覆盖。两次复制期间交叉核对图形和串口的真实查询、操作身份、目录代次和已接受字节，并查验忙碌请求未获得操作 ID。正常关机后独立读回两个文件，比较全部字节、FAT 结构及 DATA 外区域。M4 的固定负载输入延迟由 AT18 单独测量。

该入口还从来宾截图读取复制条填充宽度，检查复制字节推进及终态撤下活动条。`--workbench-transfers` 检查同一控件在文件区成功详情和中断覆盖失败详情中的像素，并用原操作记录及独立 FAT 读盘核对两种终态。宿主渲染测试覆盖最小布局、未知总长、空文件、全量接受后仍在写回及优先显示输入错误。

### T23 GPT / FAT 故障查询

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-storage-faults --timeout-secs 60
```

入口使用普通 release 内核与只读引导盘，对三张任务专用 DATA 副本分别改动 GPT 主表 CRC、主备表 CRC 及 FAT 主备 BPB 扇区大小。GPT 两例按只读导出，避免固件启动时写回 GPT。可写宿主块设备另验证 GPT 降级的写入门禁。FAT 例按可写导出，核对服务的离线门禁。工作台与 COM1 必须兑现相同只读或离线策略，保留原挂载错误并继续响应诊断。有效备份例正常关机后独立校验 FAT 路径和字节，离线两例由宿主回收。三盘均比较运行前后的整盘 SHA-256，GPT 两例另以原盘和精确补丁验证故障制作范围。[T23 故障查询契约](../mvp-plan.md#t23-gpt--fat-故障后查询契约)

### T25 AT17 资源循环与压力验证

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-resource-cycles --timeout-secs 60
```

正常循环使用普通 release 内核和一张专用可写 DATA。串口连续 100 轮执行 `cp source.bin clone.bin`、`cat clone.bin`、`rm clone.bin`。513 字节的合成源跨过扇区边界。每轮在复制和删除后分别等待工作台完成目录刷新，验证命令结果、副本的全部十六进制字节、两次目录代次和对应的操作编号。每轮恰有五笔服务操作，两次额外的 List 均来自目录刷新。256 条历史均为循环操作后，从第 53 轮起，同位置比较删除后堆用量；整段对照已分配物理帧字节。末轮再核对操作记录的保留范围、淘汰数和终态。

三个 QMP 采样点分别位于初始挂载后、末次删除后，以及其后两次空闲报告之后。验证可写 DATA 的累计读、写和 flush 次数在循环中均有增长、在空闲窗口内相同。正常关机后独立比对唯一源文件、完整 FAT 和分区外字节。逐轮证据与块设备计数位于本次循环启动目录的 `at17-cycles.json`、`at17-block-io.json`。

同一入口另用两个只读 boot-test 场景复核分配失败和事件队列溢出，再用普通内核运行两次[大目录、长输出与双会话历史压力](#t17-双会话历史表格与堆峰值入口)。五次启动各自保留串口、输入和退出证据，首个失败使入口返回非零。

### T25 AT18 空闲与复制期输入测量

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-input-latency --timeout-secs 60
```

两次无窗口启动共用 boot-test 内核、可写 DATA 和 6 MiB + 17 字节的 `source.bin`。第二次由 COM1 执行 `cp source.bin clone.bin`。两组均通过 QMP 交替注入 100 次 a / b 按下与释放，用来宾 HPET 将每次按下配对至显示该字符的帧。复制组从首次观察到已接受字节后开始，每个样本必须属于同一未完成操作，且目录仍为原代次，采样区间内进度必须增长。第 99、100 次输入的截图独立核对输入行、源文件名及复制组的进度标签。

每组在当次 `target/xtask-*` 下输出 `at18-idle.json` 或 `at18-copy.json`，保留全部样本和主机负载。各自按最近秩取第 95 个值，阈值为 150 ms。两次关机均核对 QMP 的来宾退出原因；空闲轮对照整盘摘要，复制轮独立核对 FAT、两个文件的全部内容和 DATA 分区外字节。

### T25 AT21 同盘关机与隔离中断

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --power-cycles --timeout-secs 60
```

普通 release 内核在同一张专用 DATA 上启动 20 次。每轮通过 COM1 读出上次关机前的 32 字节标识，覆盖为本次启动身份，再执行 `shutdown`。来宾确认同步、停用设备并释放 DMA 后请求关机。QMP 须观察到 `guest-shutdown`。进程退出后，用 mtools 独立核对精确路径、标识和 2 MiB + 17 字节的固定源文件，用 `fsck.fat -n` 检查结构，再比较 DATA 外区域。每轮的标识、整盘 SHA-256 和读盘输出路径记入运行目录的 `steps.txt`。

第 21 次在末轮 DATA 的独立副本上执行 `cp source.bin replace.bin`。观察到正在复制且已有部分字节被接受时，仅强制结束该 QEMU 进程组并回收，核对 SIGKILL、最后完整帧及尚未返回的命令。离线保留目录、目标读回、FAT 检查各自的输出及退出码，并复核正常盘摘要。中断时的已接受字节和断后可读内容分别记录。安装后的循环验收归属 M5。

### T28 发行打包与单盘启动

在仓库根目录使用项目工具链、离线缓存、[引导清单](../../tools/boot/manifest.tsv)和本地锁定的 Debian 工具镜像。下面两条命令分别新建一份产物。日常打包用第一条，验收候选用第二条。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask package
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask package --test-boot --timeout-secs 60
```

[打包实现](../../xtask/src/package.rs)使用全新普通 release 构建，沿用 `image` 制盘和 ESP 读回。[盘面检查](../../xtask/src/package/layout.rs)按锁定位置验证保护 MBR、两份 GPT 头和数组的 CRC、磁盘身份、两表一致性、分区类型及边界。即使一份表可恢复，打包仍拒绝降级盘。宿主整盘比较后，用只读 mtools 和 `fsck.fat -n` 核对最终镜像的 DATA 为空且结构有效。

`--test-boot` 仅从本次 `system.img` 以单张只读 VirtIO 盘启动，启动前校验新复制的 UEFI 变量。工作台必须在输入前成功列出空目录。复用 T12 的只读按键流程执行 `sync` 和 `shutdown`，核对图形帧、真实设备、同步回复、QMP 关机原因与自然退出。普通打包不启动 QEMU。两种模式均保留 `run=` 下的分步日志，启动验收另存 `boot-*/` 的串口、QMP、帧和 VARS。

成功时取 `package=` 打印的 `target/xtask-*/package/`，只使用同一次运行的四个文件。中间的 `image=` 指向本次制盘原件。

| 文件 | 读取约定 |
| --- | --- |
| `system.img` | 1 GiB raw，512 字节扇区，ESP 与 DATA 末端 LBA 均为包含端点 |
| `manifest.json` | `schema_version=1`。工作区版本来自 Cargo，`source.commit` 为 HEAD，`dirty` 表示工作树存在改动。另记 release 内核、工具和引导身份、镜像布局与摘要、启动目标。仅实际通过启动检查才写 `boot_test=passed`，普通打包为 `not_run` |
| `sources.sha256` | 相对仓库根的源码摘要。包括 Cargo 配置、锁文件、工具链、三个工作区包和 `tools/boot/` 中由 Git 列出的已跟踪及未忽略的新文件。打包前后核对两次。工作树有改动时，单凭 HEAD 无法复原候选 |
| `SHA256SUMS` | 覆盖以上三件。在产物目录执行 `shasum -a 256 -c SHA256SUMS`。核对本地源码时，在仓库根使用 `shasum -a 256 -c "$PACKAGE_DIR/sources.sha256"`，其中 `PACKAGE_DIR` 取上述完整路径 |

固定产物名，不接受目标盘、外部镜像或输出路径。每轮先写本次运行的 `package.partial/`，清单读回和全盘摘要复查通过后在同一目录改名。参数错误返回 2，构建、身份、校验或启动失败返回 1。子进程默认上限 120 秒，可设 1–3600 秒，无窗口启动另取 60 秒上限。超时并成功回收返回 124，回收失败按真实错误报告。失败时保留现场，不复用半成品。完整安装、来源信任与发行授权另行验收。[T28 验收记录](environment.md#266-t28-发行镜像与单盘启动验收)

### T29 离线安装与目标保护

`verify-install` 使用[已锁定的 Alpine 3.25.0 virt x86_64](../governance/licensing-and-sources.md#t29-linux-live-来源与许可)和现有 QEMU、固件。须已按任务授权将未改动的官方 ISO 放到仓库的 `work/t29-live/alpine-virt-3.25.0-x86_64.iso`。入口只读本地文件，不联网。宿主使用支持读取 ISO 和生成 newc 的 bsdtar，本机由 macOS 的 `tar` 提供。运行前核对剩余空间、目标、预计耗时与本轮专用盘授权。

在仓库根设置 `PACKAGE_DIR` 为同一次 T28 的 `target/xtask-*/package` 实际路径，`IMAGE_SHA256` 为从独立验收记录取得的 64 位小写十六进制镜像摘要。不要从待验证包现算摘要作为信任依据。T28 的来源清单允许描述含本地差异的构建，整盘摘要限定本次要写入的字节，未提供签名认证。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask verify-install --package "$PACKAGE_DIR" --sha256 "$IMAGE_SHA256" --timeout-secs 600
```

1. [来源核对](../../xtask/src/install/source.rs)只读取仓库内真实的四文件包，拒绝目录跳转、链接和非普通文件。把文件复制到本轮 `run=/.../target/xtask-*/` 下的 `input/`，逐项核对固定清单、v1 盘面描述、独立预期摘要和双份 GPT。外部清单不提供路径。源不合格时不创建目标。
2. [Live 装配](../../xtask/src/install/live.rs)提取并校验内核与 initramfs。追加部署脚本和本轮参数，使用全新 UEFI 变量、QEMU TCG 单核 512 MiB、无网络，从内存启动。唯一可写的来宾数据盘为本轮独占新建的 `target.raw`。宿主先核对文件身份与空白摘要，再显示目标路径、标识及容量。命令不接收目标盘路径。
3. [来宾部署脚本](../../tools/boot/live-init.sh)以 PID 1 运行，核对两张 VirtIO 整盘的唯一序列号、只读状态和容量。只读源为 `RR-T29-SOURCE`，可写目标为 `RR-T29-TARGET`。逐字节读完整盘计算 SHA-256，要求源与预期相同、目标为 1 GiB 全零。随后执行 `dd conv=fsync`、`blockdev --flushbufs`，重新读取目标计算摘要。两盘均不挂载。
4. [宿主验收](../../xtask/src/install.rs)要求来宾正常退出、串口证据完整且顺序正确，重新核对文件身份、源与目标摘要、完整字节和目标 GPT。只有通过后才输出 `installed=`。保留 `steps.txt`、`install.log`、`rr-plan`、`live.initrd`、`input/`、固件副本和目标盘。

参数错误返回 2，校验、运行或证据失败返回 1，超时且已回收返回 124。该命令默认每个子进程 600 秒，显式时限仍受来宾上限 600 秒约束。来宾 `FAIL` 记录阶段，`writes=none` 表示未开始写入，`possible` 表示可能已有修改。日志缺失或中断时不假设未写入。保留原盘，重试必须新建专用盘。移除介质后的独立启动由 T30 验收。[T29 实测与限制](environment.md#267-t29-linux-live-安装与目标保护)

### T30 安装失败与独立启动验收

沿用 [T29 的包路径和独立摘要](#t29-离线安装与目标保护)。`INSTALLED_DISK` 取正常安装输出的 `installed=` 路径，保留同目录的 `steps.txt`、`install.log`。先核对本轮专用盘、QEMU、离线 FAT 工具容器与故障注入授权。以下是两个独立入口，每次只运行选定的一项。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask verify-install --installed "$INSTALLED_DISK" --sha256 "$IMAGE_SHA256"
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask verify-install --package "$PACKAGE_DIR" --sha256 "$IMAGE_SHA256" --case "$CASE"
```

**AT19 独立启动。** [安装盘入口](../../xtask/src/install/installed.rs)只接受本仓库 `target/xtask-*/target.raw` 的独占普通文件。核对安装成功记录、来宾阶段、整盘 SHA-256 和 GPT 后复制。记录用于关联本地运行，可信摘要仍由调用方提供。四次无窗口启动各用全新 UEFI 变量和一张 VirtIO 盘，每次最多 60 秒，无 Linux 内核、初始内存盘、源盘或开发引导盘。

1. 只读启动原样副本。核对空工作台、同步、关机及盘面未变。
2. 另一副本离线向 DATA 写入固定夹具，复用[扩展文件工作流](#t18-自动演示与独立读盘)。正常关机后用独立工具读盘，再用同盘只读重启，核对结果及盘面。
3. 第三份副本在 DATA 内构造近满 FAT 卷。用原系统验证复制失败详情与电源保护。宿主收到预期证据后回收来宾，离线检查 FAT、文件与最后一簇。该轮与正常关机分开计。原盘和 DATA 之外的字节必须保持不变。

**AT20 安装失败。** [用例实现](../../xtask/src/install/trials.rs)为每个 `CASE` 单独准备本轮输入与设备映射，使用同一部署脚本，安装来宾上限 600 秒。前四项必须记录指定阶段的 `writes=none`、关机及源与目标摘要未变。入口拒绝外部 `--target`。

| CASE | 故障与判据 |
| --- | --- |
| `source-as-target` | 源和目标映射到同一个只读源副本，目标身份检查拒绝。核对实际映射的文件，不另建空白盘。 |
| `nonempty` | 仅目标末字节非零，全零检查拒绝。 |
| `wrong-size` | 目标比规定容量少一个扇区，身份检查拒绝。 |
| `bad-source` | 通过包校验后翻转源副本最后一位，来宾源摘要检查拒绝。 |
| `interrupt` | 串口进入写入，且 QMP 观察到目标写计数达到 1 MiB、低于整盘容量时，终止本轮安装来宾。必须缺少成功记录、首 MiB 与源相同且非全零、末扇区仍全零，原路径排他创建失败且失败盘摘要不变。 |

带 `--case` 返回 0 仅表示预期失败得到证实，记录 `installed=false`。缺少证据、阶段不符或出现意外成功均判失败。保留中断盘和日志，另用不带 `--case` 的 T29 命令新建空白盘重装，再对新 `installed=` 路径复验 AT19。不得复用中断盘或自动重试。[实测与留存材料](environment.md#268-t30-安装失败与独立启动验收)

### T31 内部候选交接

按[内部候选操作与交接](delivery.md)核对环境、运行步骤与故障恢复。交接时保留同一轮四文件包、独立摘要、完整制盘输出和启动记录。由[报告生成器](../../scripts/prepare-acceptance.py)复核输入，在 `target/` 下另建目录，生成声明索引和空白验收表。此步骤使用 Python 3.11+ 标准库与 Git，Git 子命令每次最多 30 秒。参数错误返回 2，核对或输出失败返回 1，失败目录不作有效材料。原有仓库治理检查仍可用 Python 3.10+。

[本地核对证据](environment.md#269-t31-内部交付材料与复验报告) · [许可与装配边界](../governance/licensing-and-sources.md#t31-内部交付材料核对)

### T32 安装后 AT21 同盘关机与隔离中断

仅在已确认 20 轮正常启动和一次隔离中断后执行。取[正常安装](#t29-离线安装与目标保护)的 `installed=` 原盘路径和该候选的独立镜像摘要。此入口不叠加 [AT19 四次启动](#t30-安装失败与独立启动验收)。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask verify-install --installed "$INSTALLED_DISK" --sha256 "$IMAGE_SHA256" --power-cycles --timeout-secs 60
```

[安装输入核对](../../xtask/src/install/installed.rs)复用成功回执、完整串口、独占普通文件、整盘摘要与 GPT 校验。禁止传入目标、选择安装负例或改变轮数。与[开发盘 AT21](#t25-at21-同盘关机与隔离中断)共用[循环与断言](../../xtask/src/vm_workbench/at21.rs)。每次只接入本轮可写安装盘副本，使用全新 VARS，无开发引导盘、Linux 内核、内存盘或源设备。每次启动最多 60 秒。

1. 在独立副本的 DATA 预置 `source.bin` 和初值为 32 个零字符的 `cycle.txt`。每轮读上次标记，写本次启动 ID 后关机。逐轮核对输入、命令回复、同步、停止设备、来宾关机和自然退出，再由工具容器读回文件并核对 DATA 外字节。20 条 `at21_cycle=` 必须连续。
2. 从末轮盘另复制整盘。仅在 `cp source.bin replace.bin` 已接受部分字节且尚未返回时终止该隔离来宾。记录截断前最后一帧、SIGKILL、离线目录、复制读回与文件系统检查各自的退出码，独立核对正常盘摘要。此观察不计为正常关机，也不能证明断电一致性。
3. 所有步骤满足且原安装盘摘要不变才记录 `installed_cycles=verified`。失败时保留运行目录，禁止续接轮次或自动重试。单批 21 次无窗口启动、22 个离线工具容器。最终报告要绑定同一干净候选。

## 5. 视觉与数据材料

采用 RadishX family-ui v26.7.3 的 Workbench 方向，项目映射以 MVP 规划为准。参考规则而非搬运外部截图、品牌或整包 UI。新界面和新交互可选用本机自部署 Penpot（界面或 MCP），也可用可编辑原型。已有设计稿、预览和评审记录原样留在原位置。

### Penpot 评审留档与恢复

1. **源稿。** 在 Penpot 下载完整的 `.penpot`，原样装入 ZIP。将 ZIP 和评审说明 `README.md` 保存在 `docs/assets/design-reviews/<任务>/<评审版本>/`，由 MVP 对应任务或专题引用。外层 ZIP 采用仓库现有二进制格式，包内保留原始文件名和字节。
2. **预览。** 从同版源稿导出原尺寸 PNG，放在评审目录的 `previews/`。在说明中标注画板、视口、成功与失败状态、焦点和评审结论。QEMU 和宿主的实测证据继续按原验收入口保存。
3. **恢复。** 首次归档或源稿换版时，从 ZIP 解包后在本机 Penpot 的项目菜单导入 `.penpot` 为独立副本。按说明核对画板、尺寸、文案、字体、布局与关键状态。有组件引用或可点击原型时，分别核对引用和代表路径。在说明中记录原始 `.penpot` 文件名与 SHA-256、导出和导入的 Penpot 版本、验证范围、结果及差异。

源稿与预览使用合成数据。评审时标明可从仓库取得的版本及恢复需要的字体、素材或共享组件来源。设计稿留证与真实 QEMU 的键盘、指针、输入隔离及文件操作验收分别记录。

UI 状态随着真实行为扩展，优先可读性、焦点、错误、长内容与资源上限。产品语言与文档语言分别处理，英文界面不允许损坏 UTF-8 路径。

颜色、间距和状态样式优先由已有语义 token 或明确的项目映射表达，不让不同页面随意增加硬编码值。复用组件与服务边界，分别核对视觉可读性及真实键盘 / 指针 / 滚动行为；不把设计图当作已实现的交互证据。

测试只用合成内容与任务专用磁盘；大镜像、敏感日志和缓存不入 Git。生成物记录生成入口、输入与版本；关键数据使用独立工具或期望复核。

## 6. 文档与交付

README 稳定定位；AGENTS / CLAUDE 启动级规则；产品 / MVP 专题维护正式契约；current 只记当前能力、阻塞、下一步；月度 devlog 保存过程；ADR 保存关键决定。具体职责见[文档导航](../README.md)。

提交遵循[仓库治理](../governance/repository-governance.md)，授权与清理遵循[协作规则](../governance/agent-collaboration.md)。交付写最终结果、实际证据、未验证项、风险和仓库状态；不把静态检查或宿主演示扩大成产品完成。

## 二进制资产门禁

本仓采用 [Radish 系列资产规则 v1](https://github.com/RadishIntelligence/.github/tree/main/asset-policy/v1)。单个二进制超过 5 MiB 时须登记例外，新增二进制合计超过 10 MiB 时提示复核。本仓的输出路径和例外以 [policy.tsv](../../.radish-assets/policy.tsv) 为准。

新克隆在仓库根目录运行 `git config --local core.hooksPath .githooks` 启用本地钩子。PR 检查会核对新增提交中的资产。可用 `bash .radish-assets/check.sh --staged` 检查暂存区。
