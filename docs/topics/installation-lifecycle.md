---
maintenance: normative
---

# 安装与系统生命周期

本专题负责构建、正常退出、跨能力复验和安装交接。[操作手册](../development/delivery.md)说明如何执行，[证据索引](../records/evidence.md)记录候选身份、原件留存及缺口。

[子专题与任务归属](../mvp-plan.md#installation-lifecycle) · [验收矩阵](../mvp-plan.md#16-验收矩阵与需求追踪) · [运行记录](../records/README.md)

各 T 小节保留引入时的输入、失败行为和通过条件。后续任务扩展同一能力时按后续契约执行。旧批次的额度和临时限制见[历史记录](../records/environment/slice-history.md)。

## 8 构建运行与安装交付

[Cargo workspace](../../Cargo.toml) 的成员为 kernel、xtask 和 host-runner。其余目录按模块或材料列出。

### 工作区结构

| 目录或 crate | 职责 |
| --- | --- |
| kernel | 启动入口、平台适配、内存、中断、设备与电源 |
| kernel/src/services、runtime_contract | 数据契约与服务实现；以 no_std + alloc 为共同基线 |
| kernel/src/shell、kernel/src/workbench | 命令与结构化查询；视图、控件和双应用交互 |
| host-runner | 模拟显示和输入；校验页或只读测试镜像 |
| xtask、scripts、tools | 构建和镜像工具；验收夹具；字体和图标资源 |
| docs、tools/boot/licenses、tools/host/licenses | 架构决策、运行说明、验收记录；许可证清单 |

### 统一入口

构建、运行与虚拟机验收统一由 `cargo xtask` 调度。使用项目锁定的 nightly，实际命令见[开发规范](../development/runbooks/build-boot.md#t01-本地入口)。各入口须提供明确的参数说明、退出码、时限和输出位置。开发 shell 包装仅转发至同一 xtask 实现。

| 用途 | 入口与证据 |
| --- | --- |
| 构建与测试 | `help`、`check`、`build --profile dev`、`build --profile release`（两种构建均可加 `--fresh`）、`test --host`、`test --vm`。基础套件与 `test --vm --workbench-only` 等专项分别记录。 |
| 开发盘与工作台 | `image`、`run --serial`、`run --gui`、`ui --host [--disk IMAGE] [--gui]`。[`demo`](../development/runbooks/workbench.md#t18-自动演示与独立读盘)执行扩展工作流，[`demo --gui`](../development/runbooks/workbench.md#t13-cocoa-人工演示入口与清单)执行开发盘两窗人工清单。 |
| 打包与交接 | [`package [--test-boot]`](../development/runbooks/installation.md#t28-发行打包与单盘启动)复用制盘实现，独立输出四文件包。[交接脚本](../development/runbooks/installation.md#t31-内部候选交接)另行核对同一提交的启动验收包，生成声明索引和空白报告。 |
| 部署与写前保护 | [`verify-install --package`](../development/runbooks/installation.md#t29-离线安装与目标保护)使用独立镜像摘要，在新建空白盘上安装。显式选择 `--case` 检查单一故障。 |
| 安装后验收 | [`verify-install --installed`](../development/runbooks/installation.md#t30-安装失败与独立启动验收)默认在已验证安装盘的副本上执行四次独立启动。追加 [`--power-cycles`](../development/runbooks/installation.md#t32-安装后-at21-同盘关机与隔离中断)单独执行 AT21。 |

构建在宿主执行；镜像制作使用锁定的 Linux 工具环境，复用 GPT、mkfs.fat 和文件复制工具。固定工具链、固件、机器配置及依赖，并记录版本和校验值。目标是可重复构建和运行，不在首版承诺镜像逐字节可重现。

### 安装介质

宿主从[锁定的 Alpine Linux Live 介质](../governance/licensing-and-sources.md#t29-linux-live-来源与许可)提取内核与初始内存盘，在内存中加载部署脚本和本次参数。部署时只接入只读源镜像副本和新建的 1 GiB 空白目标盘。安装前展示目标容量与标识，按序列号、读写属性、容量和摘要核对两盘，拒绝源介质、非空盘和不符合规格的目标。

部署程序验证源镜像，写入整盘，执行写回，再从目标盘读取并校验。任何步骤失败都不能报告安装成功。中断后保留失败磁盘用于诊断，重新创建空白虚拟盘再安装，不自动覆盖已变为非空的目标。完成后移除安装介质，使用新的 UEFI 变量存储验证从目标盘启动，避免依赖安装环境留下的启动项。

### 首版交付包

交付源码与锁定依赖、system.img、安装介质、QEMU 启动脚本、校验清单、许可证声明、用户操作说明和 acceptance-report。报告记录代码版本、环境、用例结果、日志及截图位置。内部评估采用[本地装配与交接](../development/delivery.md)，由 xtask 编排 QEMU 启动，安装介质留在受控宿主。按[来源与许可清单](../governance/licensing-and-sources.md#t31-内部交付材料核对)区分随盘内容和仅本地使用的材料。

镜像生成和安装仅操作任务创建的文件及测试虚拟磁盘。开发用磁盘副本与发布镜像分开保存；重新生成启动镜像不能默默覆盖用户数据盘。

## 任务契约与通过条件

<a id="t01"></a>

### T01 建立可编译工作区与环境清单

[任务、前置与证据](../mvp-plan.md#t01-建立可编译工作区与环境清单)

**通过条件：**干净目录能编译最小 no_std 内核，宿主与内核依赖隔离；环境清单记录 QEMU、机器版本、固件、Rust 与功能开关。

#### T01 实施契约与验证入口

本节仅描述 T01 首批工程，不扩大到 T02 引导或业务功能。实施顺序为工作区与工具链选择、真实内核链接、宿主检查与失败测试、CI 接入及证据收口；每步保留实际输出，失败停在对应阶段。以下文件和三个实际入口已实现；本地验收见环境清单，远端 CI 与产品运行分别记录。

**最小文件与依赖范围：**

| 位置 | 具体职责与边界 |
| --- | --- |
| 根 Cargo.toml / Cargo.lock | T01 虚拟 workspace 当时仅含 kernel 与 xtask，T07 增加 host-runner；edition 2024、resolver 3，default-members 为 xtask。产品版本仅由 workspace.package.version 提供，成员继承；当时开发版本为 26.10.0-dev，publish=false，不创建 tag 或宣称发行 |
| rust-toolchain.toml | 工具链日期的唯一配置源：nightly-2026-10-13、minimal、rust-src / rustfmt / clippy、x86_64-unknown-none；不把 macOS host 后缀写入跨宿主配置，不改全局默认 |
| .cargo/config.toml | xtask alias 只转发到宿主包；裸机 flags 仅放在对应 target 段。不开 workspace 全局 build.target，不把 kernel 的链接脚本或 panic 设置传播到宿主 |
| kernel/Cargo.toml、kernel/src/main.rs | 包名 radishroot-kernel，no_std / no_main，最小不返回的入口和 panic handler；不分配堆、不访问设备、不输出启动成功。关闭该裸机 bin 的宿主 test / bench harness；暂不建立库或业务模块 |
| kernel/linker.ld、kernel/build.rs | 链接布局单一来源；build.rs 只用标准库，按 CARGO_MANIFEST_DIR 取得脚本绝对路径，向本包 bin 发出链接参数、OUT_DIR 下的 linker map 输出和 rerun-if-changed，不编译 C、下载资产或实现产品行为 |
| xtask/Cargo.toml、xtask/build.rs、xtask/src/ | 包名 xtask，宿主 std；承担参数解析、前置检查、子进程执行、ELF 结构检查和结果记录。build.rs 仅记录编译器 commit / host，运行前与项目工具链核对；按这些实际职责组织模块，不依赖 kernel，不构造通用插件 / 进程管理框架 |
| .github/workflows/pr-check.yml、scripts/check-repo.py 及其 tests | Rust 检查进入既有 Candidate Quality；同步任务集合、超时规则与拒绝回归，详见下文 |

第一批不引入 crates.io / Git 第三方 crate；kernel 仅使用预编译 core，xtask 与 build.rs 仅使用标准库，Cargo.lock 由实际 workspace 离线生成并提交。保留 rust-src，但不启用 build-std、不新增自定义 target JSON、完整 LLVM 或交叉 C 工具链。system-core、services、shell、ui、host-runner 在有实际职责时再建立；alloc / allocator、Limine 配对与内存、设备初始化分别留在对应后续任务。

**工具链与目标隔离：**本机 RUSTUP_TOOLCHAIN=1.96.0 仍有效，初次入口显式使用 `cargo +nightly-2026-10-13 xtask …`。本地执行前设置仅本进程的 RUSTUP_AUTO_INSTALL=0，缺工具链 / 组件直接失败，不隐式安装。xtask 在仓库根清除仅探测子进程的 RUSTUP_TOOLCHAIN，让 rustup 按项目文件解析指定工具链；若解析来源是目录 override 或默认值则报错。将实际运行工具链与该解析结果比较，子命令使用同一已装工具链的 rustup run，不带 --install；不另抄一份日期到 Rust 常量、alias 或 CI。官方选择规则与自动安装开关见 [rustup overrides](https://rust-lang.github.io/rustup/overrides.html)、[环境变量](https://rust-lang.github.io/rustup/devel/environment-variables.html)。

宿主 triple 从选定 rustc -Vv 取得；宿主 check / clippy / test 与 kernel build / clippy 分别指定包和目标，禁止用 workspace 全量命令把 xtask 编成裸机或把 kernel 硬件入口当宿主测试。T02 新增无硬件访问的 kernel lib，允许仅以 `--lib` 运行其纯校验测试。检查会影响编译结果的外部 RUSTFLAGS / CARGO_ENCODED_RUSTFLAGS、CARGO_BUILD_TARGET、编译器 / linker override 和上层 Cargo 配置，只报告相关键及冲突，不打印整个环境或凭据。T01 对外部 Cargo 配置文件整体拒绝；项目配置只接受 xtask alias 与裸机 target 的 rustflags，工具链文件接受当前单行 schema，未知键或重复键拒绝；冲突时要求明确修正，不通过静默忽略或切换 target 继续。Cargo 分层配置和 target flags 依据[官方配置说明](https://doc.rust-lang.org/cargo/reference/config.html)。

**最小链接契约：**采用内置 x86_64-unknown-none 与 rust-lld GNU 模式，沿用 kernel code model、无 red zone、panic=abort；对裸机目标明确采用 static relocation 和非 PIE 链接，产出 ELF64 little-endian x86_64 ET_EXEC。链接脚本以 `0xffffffff80000000` 为 T01 虚拟链接基址，入口 `_start` 位于可执行段；按 4 KiB 对齐分离 text RX、rodata R、data / bss RW，空只读 / 数据段允许省略，禁止 RWX 段、动态解释器及动态链接段。入口、panic handler 仅形成最小不返回路径；Rust 2024 的导出符号 unsafe 属性须注明唯一符号与调用前提，不引入硬件 unsafe。

上述地址只约束静态产物，不代表已建立分页、物理装载地址或启动栈；实际加载及协议响应由 T02 完成。用 linker ASSERT 与产物检查同时拒绝入口 / 段布局错误，不以吞掉未知 alloc section 的方式让链接通过。脚本根据[LLD 文档](https://lld.llvm.org/ELF/linker_script.html)已实现的基本语法编写，最终以本机 LLD 23.1.3 的真实链接验证；不假定网页新版本中的全部功能在当前工具链可用。

**实际入口与失败行为：**

| 入口（统一前缀 cargo +nightly-2026-10-13 xtask） | 实际工作与成功条件 |
| --- | --- |
| check | 工具链 / 组件 / target / 配置前置检查；fmt --check；宿主与裸机分别 check / clippy 并拒绝警告。此命令不代替最终链接 |
| build --profile dev 或 release，可加 --fresh | 以 --locked --offline 显式构建 radishroot-kernel 的裸机 bin；使用本次输出文件检查 ELF，成功记录产物路径与身份；无输出、错误格式或子进程失败均不得成功 |
| test --host | 只运行 xtask 的真实宿主测试，包括参数、配置冲突、ELF 边界及子进程失败；不声称运行了裸机单元测试或 QEMU |

首次生成 Cargo.lock 使用 --offline，之后所有构建、检查、测试及依赖查询的 Cargo 子命令均使用 --locked --offline；fmt 只做检查、不改文件。初始只实现这三个子命令和 help；image / run / demo / package / verify-install 等未知或尚未实现的命令返回使用错误，不能空返回成功。退出码约定为 0 成功、2 参数错误、1 前置 / 构建 / 校验失败、124 超时；子进程原始退出码或信号单独记录。单个 Cargo 子进程初始上限 120 秒，可显式调整并记录；超时先停止本任务进程组并等待回收，不能残留 rustc / linker 或将半成品记为有效。

日常输出位于忽略的 target/；--fresh 为本次执行新建唯一子目录，同时关闭增量编译，不删除或复用旧目录。独立验收记录放在 evidence/ 下的任务目录，包括源码提交与工作树状态、工具身份、命令 / 目标 / features、锁文件与产物摘要、各阶段退出结果。摘要由已有系统工具读取，不为此引入散列 crate。目标目录创建冲突、符号链接越界或写入失败即停止；失败记录和成功产物分开标记，无后台常驻服务。

**验证矩阵与独立证据：**

| 验证 | 具体方法与通过标准 |
| --- | --- |
| 干净链接 | 新 target 子目录分别完成 dev / release 的真实 cargo build；核对不是复用旧产物，最终文件为 x86_64 ET_EXEC、入口位于 RX LOAD 段、无 PT_INTERP / PT_DYNAMIC / RWX，文件区间及内存区间合法；不把 cargo check 算作链接成功 |
| ELF 检查器 | xtask 只实现本任务需要的只读 ELF64 header / program-header 检查，不写通用加载器；限制输入 64 MiB、program header 数量 128，偏移 / 大小 / 地址计算用 checked arithmetic；检查 filesz≤memsz、LOAD 排序与不重叠、对齐及文件边界，允许空段按契约省略 |
| 独立核对 | 最终 ELF 另用系统 file 确认架构，并在 evidence 中用独立 Python struct 读取头和 program headers，对照本节手写期望及 linker map，核对 ELF entry 与 _start 地址相同；不调用 xtask 的解析实现作第二证据，不据静态结果宣称可启动。字段定义依据 [ELF Header](https://gabi.xinuos.com/elf/02-eheader.html)与[Program Header](https://gabi.xinuos.com/elf/07-pheader.html) |
| 宿主 / 内核隔离 | 保存分别限定 package / target 的 cargo tree、metadata 与 features；检查 lockfile 无外部包、kernel 无 std 或宿主运行依赖，build.rs 的宿主 std 仅属构建阶段。禁止以无第三方包推断已经验证未来共享核心 |
| ELF 负向用例 | 用手工确定布局的合成字节 fixture，分别覆盖截断头、非 ELF / 错架构、表区间越界或整数溢出、filesz>memsz、入口越出可执行段、非法对齐、重叠 LOAD、RWX 和动态段，逐项核对错误类别；不由生产解析器生成期望值 |
| 执行失败用例 | 覆盖缺工具链 / target、错误工具链选择、外部配置冲突、未知参数、子进程非零和超时；仅用任务临时目录与可回收测试进程，不卸载用户组件、不改 rustup 配置、不改真实内核源来制造失败 |
| 仓库 / CI | 本地运行治理检查、检查器回归和上述 Rust 入口；CI 同一候选中所有组件成功才允许 Candidate Quality 通过；本地结果不等于远端 Actions 已运行 |

**CI 同步范围：**在现有 ubuntu-24.04 工作流新增 rust-checks，调用同一 check、test --host 和干净 dev / release build 入口；保留 repo-hygiene，Candidate Quality 的 needs 明确包含两项。Rust 安装阶段按仓库 rust-toolchain.toml 解析 host 与组件，允许该 CI 步骤从官方源安装；后续构建关闭自动安装并离线锁定依赖，不增加工具链版本常量或浮动第三方 action。日期清单中的 Linux x86_64 宿主组件已标为 available，尚未在 runner 安装或运行；scripts/ci-rust.py 从同一工具链文件读取配置，仅 install 模式且位于 GitHub Actions 时允许安装，verify 模式复用四次 xtask 调用。新 job 预算 15 分钟，原治理 job / 聚合 job 的 5 / 2 分钟不变；检查器改为精确的逐 job 基线，不放开任意任务或取消超时校验。

同步修改 scripts/check-repo.py 中写死的 job 集合、needs 与各 job 约束，补充其实际聚合脚本回归：缺任一预期任务、failure、cancelled、skipped 和未知任务集合都不得通过；不关闭既有拒绝测试。checkout commit、只读权限、PR / 手动触发及禁止忽略失败的规则保留；本批仅同步本地实现，不改远端 Ruleset、push、PR 或启动 Actions。

T01 收口须同时具备真实工作区、工具链 / 配置单一来源、两种 profile 的干净链接、宿主检查 / 负向测试、依赖隔离记录及 CI 配置同步；已运行的本地与远端证据分开记录。T01 通过仍不代表 AT01 / AT23 或 M0 通过；T02 的十次启动、串口、引导响应校验不并入本批。

<a id="t12"></a>

### T12 正常 sync、reboot 与 shutdown

[任务、前置与证据](../mvp-plan.md#t12-正常-syncreboot-与-shutdown)

**通过条件：**正常关机先 flush 后电源请求；一次注入 flush 失败阻止安全关机并保留界面错误；重启用同一磁盘。

#### T12 实施契约与验证方案

- **入口与共享状态：**在唯一 Shell 命令表加入无参数的 `sync`、`reboot`、`shutdown`，串口和图形终端使用同一类型化服务请求及操作记录。工作台显示实时电源状态与错误，历史命令保留原结果；“同步完成”“已准备电源请求”“实际正常退出”分别表达，不能把准备完成写成关机成功。原有六命令契约不变。
- **停写与排空：**单 BSP 服务仍同步独占执行，无跨请求文件句柄、异步写缓存或未完成文件请求。电源请求取得服务独占权后关闭新修改入口，先前请求已完成或失败；显式记录 Drain 边界，再执行既有 FAT 卷 flush、unmount 和真实设备 flush。文件 flush 已由此前每次修改请求完成，不虚构再次刷新不存在的文件句柄。`sync` 成功后恢复正常服务；reboot / shutdown 保持停写，直到设备停止及平台请求。失败后不开放写入，不提供强制关机或自动重试。
- **失败与身份：**离线、缺 flush 能力、同步、设备停止或平台验证失败均阻止电源请求，保留原操作 ID、真实阶段 / 原因及持久化边界。纯同步不产生虚构文件 ChangeEvent。电源准备结果不是 Succeeded 电源终态；后续设备 / 平台错误更新同一操作记录，界面实时保留，help / operations / explain 仍可诊断。已停止设备不再用于文件查询；设备未确认停止时不释放 DMA 缓冲，也不请求正常电源。
- **固定平台：**沿用 QEMU 11.1.2 / pc-q35-11.1 / TCG / qemu64、现有 ACPI 只读范围与校验和规则。核对 FADT 的 PM1 控制与 reset GAS，仅接受该固定 ICH9 布局；S5 类型按锁定 QEMU 源码为 0，reset 值取经验证的 FADT。不新增 AML 解释器、依赖或猜测端口 fallback。不支持或寄存器写入后仍运行则显式失败，不能 halt 冒充关机。平台请求前确认设备 reset=0、bus master 关闭及 DMA 回收安全。
- **重启与宿主证据：**保留 `-no-reboot` 将真实 guest reset 转为可观察的正常进程退出；只有核对 QMP 的 guest-reset 事件、guest 同步 / 停机记录和无宿主强杀后，编排才重新打开同一 DATA 专用盘并发放新 boot_id。该受控重启链包含两个 QEMU 进程，分别记录；不宣称同一进程内连续重启。避免 fw_cfg 的每进程固定身份在重启后复用旧内存操作 ID。shutdown 必须有 guest-shutdown 事件及自然退出；故障例由宿主结束，明确与正常电源区分。
- **验证：**宿主覆盖解析 / 参数拒绝、真实 FAT sync、停写、无虚构变更、失败阶段与同 ID 记录、设备停止 / 平台错误及错误展示；执行 fmt / check / 严格 clippy、宿主测试和 dev / release 链接。`test --vm --power-only` 复用真实图形 / UART 输送入口，覆盖 sync、shutdown、受控 reboot / 同盘读回、卷同步失败、设备 flush 失败、平台拒绝和只读同步；退出后独立 mtools / dosfstools 检查字节、结构与 DATA 外不变。按影响回归 T11 四例、T09 七例和默认启动。没有真实退出及独立读盘证据前不勾选 T12；不自动扩大为完整 AT14、安装或 M1。


平台依据为锁定版本的 [QEMU ACPI 构表](https://github.com/qemu/qemu/blob/v11.1.2/hw/i386/acpi-build.c)与 [ACPI 控制实现](https://github.com/qemu/qemu/blob/v11.1.2/hw/acpi/core.c)，仅核对协议行为，不复制第三方实现。

<a id="t13"></a>

### T13 M1 演示入口与首轮真实验收

[任务、前置与证据](../mvp-plan.md#t13-m1-演示入口与首轮真实验收)

**通过条件：**完整完成第 9 节 Golden Path，附输入 / 界面 / 事件 / 独立文件字节证据；缺陷与未实现范围可见；M1 明确标为内部预览。

#### T13 首轮实施契约

- **候选与材料。** 从 `dev` / `c55ff01` 接续。`xtask demo` 沿用锁定开发环境，使用普通 release 内核、只读引导盘、独立可写 DATA 副本与每次新复制的 UEFI VARS。首启前用独立 FAT 工具准备并校验合成材料，`hello.txt` 必须不存在。命令与详情都经现有工作台和共享服务。
- **首启与关机。** 经 QMP 实际键鼠输入完成第 9 节创建、自动列表、详情和同名冲突。核对列表来源和详情关联原写入 ID，阶段事件覆盖校验、写入、文件写回和设备 flush，同名拒绝保留原内容。随后输入 `shutdown`，核对同 ID 的同步、设备停止、平台请求顺序、QMP `guest-shutdown` 与进程自然退出码 0。
- **独立读盘与再启动。** 首个 guest 完全退出后，只读核对路径、长度、原始字节、FAT 结构与 DATA 外字节，再以新进程只读打开同一 DATA 副本。第二次实际列表和 `cat` 读回原内容，以 `explain` 验证旧操作引用因启动身份不同被拒绝，并正常关机。两次启动保留独立 `boot_id`，再启动后核对整盘摘要。
- **失败与证据。** 同步失败、提前退出、错误 QMP 原因或独立读盘不符时在对应阶段失败，保存串口、QMP、帧、盘与工具输出，读盘通过后才允许第二次启动。首轮失败对照复用独立 DATA 的 `t12-volume-fail`，核对原阶段、原 ID、停写与无平台请求。人工 GUI、AT06 宿主与 guest 等价、AT07 交互、M1 输入延迟与内存测量分开留证。新增 VM 次数、磁盘、时限和清理预算在运行前确认。

#### T13 Cocoa 人工验收契约

- **入口与边界。** 基于 `dev` / `408bac8` 增加 `xtask demo --gui`。沿用首轮夹具、普通 release 内核、专用 DATA、两次启动和共同的关机 / 独立读盘断言。每次使用新 UEFI VARS 和任务内 Cocoa bundle，窗口时限取 `--timeout-secs` 与 600 秒的较小值。QMP 采集帧、退出事件，并在次启读回后预填 `explain` 和首启成功写入 ID 的启动部分。冒号、操作序号、Enter 及其余交互由操作者提供。
- **交互与证据。** 按 [人工验收清单](../development/runbooks/workbench.md#t13-cocoa-人工演示入口与清单) 顺序操作，等待检查点取帧。首启核对自动列表、鼠标释放和打开同 ID 详情、Tab 焦点、Shift+Tab 与 Enter 关闭详情及冲突详情。次启核对只读列表、原内容、旧 ID 拒绝和关机。预填前后及提交后分别取帧，依据 QMP 和 guest 输入记录区分宿主预填与实体按键，逐字节核对提交的完整 ID，并保留键盘释放及 Shift 冒号证据。实体鼠标证据由首启提供。原生窗口中的可读性和实际输入来源由操作者记录。
- **停止条件。** 跳过证据点、错误的操作结果、关机失败、提前关闭或超时均保留失败材料。须先验证自然关机及独立读盘，再打开同一 DATA。窗口运行资源单独批准，人工结果与 AT06、完整 AT07、输入延迟和内存测量分开记录。

#### T13 AT06 命令等价复验

- **输入与后端。** 以 AT05 已验收的本地候选接续，使用同一份命令字节。宿主通过共享串口输入解码器和内存块设备上的真实 FAT 夹具运行，guest 通过现有 T09 私有串口、实际块设备和新专用 DATA 运行。两侧从空卷开始。序列覆盖空列表、缺参数、未知命令、含空格的路径、1024 字节边界创建、同名拒绝、1025 字节整行丢弃以及后续读回、列表和操作记录。上述数字对应 M1 验收，T17 的同一入口改验 4096 / 4097 字节。
- **比较与失败。** 逐条对照命令回复与输入错误。只替换经校验的当前启动及卷身份，保留操作序号、命令序号、字段类型、阶段、错误来源和副作用。独立期望确认解析错误无操作、冲突零写入、超限无回复且下一条仍可执行。guest 停止并退出后用独立工具核对精确文件和 DATA 外字节。
- **证据边界。** `test --host --shell-equivalence` 只核对宿主结果，`test --vm --shell-equivalence` 额外比较真实串口 guest。图形终端的 AT06 补验另行登记。实跑前单独确认该轮资源额度。
- **图形入口。** 复用同一输入和工作台键盘驱动，通过 guest 接收事件重建输入。图形端在超限时显示提示，Enter 清空整行且不产生回复，后续读取恢复。对照宿主结构化结果时，单独核对启动检查、文件区初始列表和写入后的自动刷新三个额外只读记录，再比较用户命令和对应的操作顺序。保存超限帧、恢复帧和独立读盘材料。

#### T13 AT07 工作台交互复验

- 在 1024 × 768 的只读专用镜像中，经 QMP 驱动鼠标与 Tab / Enter。依次核对双面板、终端铺满、文件区铺满和返回双面板。核对可见焦点、只读错误的文字和同一操作的详情，以及文件区通过键盘刷新。M1 的操作详情是底部抽屉，M2 的模态确认按验收矩阵另验。
- 候选 A A2 作为 MVP 之后的独立增量，补充核对 `DiagnosticExport` 的 Tab 入口、目标路径对话框和卷外路径的 `InputInvalid` 服务前拒绝，可写来宾写回与独立 FAT / JSON 读回见[独立专项记录](../records/acceptance/candidate-a.md#a2-可写来宾与独立读盘)。AT07 原有通过条件不变。
- 保留 guest 状态、实际输入轨迹和帧，使用同一只读盘进行宿主逐像素重放，同时用独立期望核对字形、焦点边框、留白和 framebuffer 格式。T07 的实际裁剪及宿主非紧密 stride 证据继续引用原报告。比较启动前后整盘摘要，运行额度单独确认。

#### T13 M1 空闲输入与内存测量

- 只读工作台空闲时，通过 QMP 交替按下和释放 A、B 键。逐次确认实际输入并等待对应帧，收集 100 个按下样本。起点为 PS/2 接收 make 字节后的 guest HPET 时间，终点为同一 guest 完成该次 framebuffer 写入后的时间。按序号、输入长度和帧代次配对，缺样、乱序、输入重置或未绘制均失败。采用最近秩 P95，第 95 个排序样本须不超过 150 ms。
- 保存原始样本、可见输入帧、主机与负载、内核保留范围、堆容量和采样用量、framebuffer 与后台页、DMA 活动页及 UI 固定上限。帧采样用量与分配瞬时峰值分别看待，UI 动态分配和 FAT 临时缓存随各自资源计量。复制期数据随 T25 / AT18 的真实复制工作负载采集。

<a id="t24"></a>

### T24 扩展主路径自动化与独立校验

[任务、前置与证据](../mvp-plan.md#t24-扩展主路径自动化与独立校验)

**通过条件：**已有验收按版本重放；故意破坏预期可使检查失败；不能只搜“成功”文案或由生产服务生成唯一预期。

<a id="t25"></a>

### T25 资源、循环与输入响应测量

[任务、前置与证据](../mvp-plan.md#t25-资源循环与输入响应测量)

**通过条件：**正常循环内容一致；分配未持续增长，固定池 / 缓存可解释；空闲与复制各 100 次输入 P95 满足基线；测量范围可追溯。

AT18 两轮使用同一计时内核、专用可写 DATA 和初始目录。以串口启动复制，图形键盘交替输入 100 个字符。每个字符配对来宾收到按下码的 HPET 时间与首次显示该字符的 framebuffer present；复制组逐帧核对同一进行中操作、字节进度和已提交目录。两轮分别按最近秩求 P95，正常关机后独立核对复制结果。

AT17 的正常循环在一次来宾启动中使用同一张可写 DATA。100 轮均新建副本、读回全部跨扇区内容并删除。FAT 后端按请求挂载，单次复制的各数据块共用该次复制的挂载。每轮等待两次目录刷新，记录操作编号、目录代次、堆、物理帧和待处理状态。按同一循环位置比较固定历史填满后的资源，正常关机后独立检查 FAT。大目录与长输出、分配失败和事件溢出使用各自的隔离启动。

AT21 在同一张可写 DATA 上运行 20 次。每次先读上轮标识，再写本次启动标识，正常关机后由独立 FAT 工具核对全部路径、文件字节及结构。第 20 次关机后克隆该盘，在副本的复制过程中强制中断，保留目录、目标文件读回和文件系统诊断，单列中断观察。

<a id="t26"></a>

### T26 关键故障回归与交互复核

[任务、前置与证据](../mvp-plan.md#t26-关键故障回归与交互复核)

**通过条件：**AT04、AT07、AT11–AT18、AT22、AT24 的已实现范围全部复验；P0 / P1 清零；宿主模拟通过不替代 QEMU 复核。

<a id="t27"></a>

### T27 开发镜像候选与范围收口

[任务、前置与证据](../mvp-plan.md#t27-开发镜像候选与范围收口)

**通过条件：**除安装类 AT19–AT20 及最终交付材料外均有候选证据；无未解释范围缺口；此时仍不标最终 MVP 完成。

<a id="t28"></a>

### T28 完整发行镜像与校验清单

[任务、前置与证据](../mvp-plan.md#t28-完整发行镜像与校验清单)

**通过条件：**干净 NVRAM 可启动；主备 GPT 与分区边界有效；校验清单完整；重新打包不覆盖开发数据盘。

**实施与失败边界**

- `cargo xtask package` 只用锁定工具和普通 release 内核，在本次运行的独占目录生成 `system.img`、版本化 `manifest.json` 和校验文件。清单区分源提交与工作树状态，记录实际构建输入、版本、容量、布局和摘要。只接受命令规定的选项，不接收目标盘或输出路径。
- 从成盘核对主备 GPT、ESP 引导内容及空 DATA。读回清单并重新计算摘要，校验失败或超时返回非零，只保留诊断材料。仅在所选检查全部通过后公布产物目录。
- `package --test-boot` 以该镜像作为唯一只读系统盘，使用全新 UEFI 变量进入工作台，确认同步和正常关机。独立核对破坏摘要的反例，并以带合成文件的开发盘核对两次打包前后整盘摘要。不同批次各自校验，不要求 FAT 时间戳或镜像摘要相同。
- 本项只提供 AT19、AT23 的打包和启动证据。Linux Live、空白目标盘写入、移除介质后的独立启动及完整安装复验由后续任务覆盖。

<a id="t29"></a>

### T29 Linux Live 安装载体与目标保护

[任务、前置与证据](../mvp-plan.md#t29-linux-live-安装载体与目标保护)

**通过条件：**只对专用空白规定容量虚拟盘写入；排除源盘 / 启动盘；先验源、再写入、flush、读回比较；安装结果不靠工具退出码单独判断。

**安装契约与失败边界**

- [`verify-install --package`](../development/runbooks/installation.md#t29-离线安装与目标保护) 只接受本仓库 T28 产物目录和另行核对的整盘 SHA-256。先将四个固定文件复制到本轮独占目录，在副本上核验清单、容量和主备 GPT。目标由工具新建，不接受宿主设备、既有目标或任意 QEMU 参数。
- 从[固定 Alpine Linux virt x86_64 介质](../governance/licensing-and-sources.md#t29-linux-live-来源与许可)提取内核和 initramfs，在内存中加载部署脚本与本次校验信息。启动介质不作为来宾块设备。无网络，不挂载源、目标文件系统。用不同 VirtIO 序列号、只读属性、容量和全盘空白检查识别目标，不依赖盘序。
- 写前显示源与目标身份、容量，核对源摘要。来宾整盘写入、刷新并重新读取。退出后宿主独立核对源与目标的完整字节、摘要及 GPT。拒绝、失败、超时、串口证据缺失或读回不符都不得报告成功，保留现场，不自动重试。移除介质后独立启动和完整失败矩阵归 T30。

<a id="t30"></a>

### T30 安装失败与独立启动验收

[任务、前置与证据](../mvp-plan.md#t30-安装失败与独立启动验收)

**通过条件：**拒绝场景未写目标；中断不报成功，保留失败盘并用新空白盘重做；移除介质、全新 UEFI 变量后独立启动并通过扩展 Golden Path。

**验收设计与边界**

- 复用 `verify-install`。安装盘仅从本仓库成功安装的独占目录读取，核对安装记录、整盘预期和 GPT。每次只挂本轮安装盘副本，使用全新 UEFI 变量，不带 Linux 内核、初始内存盘、源镜像或开发引导盘。
- 先核对未加夹具的安装盘副本能进入空工作台并关机。正常操作副本只在 DATA 增加固定夹具，执行目录、写入、冲突、预览、复制、重命名、跨页定位、关机读回及重启。另用近满卷副本验证复制失败、操作详情和盘面副作用。
- 误选源、非空、错容量及坏源分别建盘，验证拒绝阶段、没有进入写入、源与目标前后摘要一致。安装介质仅在内存中，入口不开放对外指定目标。另用 QMP 观察真实目标已写部分字节后中断，核对失败盘内容并保留现场。新盘重装后重新独立启动及复验。负例通过只表示观察到预期失败。

<a id="t31"></a>

### T31 整理操作说明与交付来源

[任务、前置与证据](../mvp-plan.md#t31-整理操作说明与交付来源)

**通过条件：**复现入口和说明相符；原创与第三方许可满足拟交付方式；产物来源可追溯，未验证结论明确留空；材料交给 T32 独立复验，不预填最终通过。

**交接契约与边界**

- 沿用源代码在受控宿主本地装配和内部评估的交付方式。保留原版许可、锁定依赖和第三方声明。安装介质由锁定的 Alpine 原件与部署脚本在本地组合。工具容器、QEMU、固件和 ISO 不进入系统镜像或仓库。
- 交接材料从同一轮 `package --test-boot` 的四文件包及成盘读回目录派生，独立核对可信清单摘要、Git 提交、构建输入、依赖与声明。材料缺失、版本或摘要不符、存在本地构建差异或无启动记录时停止，不覆盖旧报告。保持打包、安装和启动的 xtask 契约。
- 按第 16 节的实际 AT / FR 关系生成空白验收报告，区分自动证据、人工操作、未验项、问题与发布授权。材料核对通过不能替代同一候选的安装后验证或最终评审。

<a id="t32"></a>

### T32 完整候选端到端复验与交付审查

[任务、前置与证据](../mvp-plan.md#t32-完整候选端到端复验与交付审查)

**通过条件：**按干净环境说明构建与运行，全部验收有通过证据；安装后主路径和正常循环成立；任务 / FR / AT 无悬空项，产物与证据同源，发布阻断缺陷为零。未执行 / 受阻不算通过；对外发布另按授权执行。

**安装后 AT21 复验契约**

- `verify-install --installed` 显式追加 `--power-cycles` 才执行循环。沿用安装成功回执、独立预期摘要和 GPT 校验，输入原盘只读。复用开发盘 AT21 的命令、夹具和验收判据，每次用全新 UEFI 变量，直接从该轮唯一的可写副本启动，移除所有安装输入与开发引导盘。
- 同一副本连续完成 20 次启动。逐轮核对上次标记、覆盖、正常关机、独立 FAT 读回、启动身份和 DATA 外字节。只在第 20 轮验完后另建副本，确认复制已接受部分字节且未返回时强制中断。独立记录观察与各工具退出码，复核正常盘和安装原盘未被中断修改。
- 缺少回执、证据不符、重复身份或意外退出均停止并保留现场。开发盘和不同候选的预验只作对照，不能计入最终候选的安装后验收。

## 18 风险、冻结点与变更

| 风险 | 触发信号 | 对策与关闭节点 |
| --- | --- | --- |
| no_std 依赖组合不兼容 | std 渗入、nightly / API 不匹配 | T01–T05 固定候选并实际编译 / 运行；替换单一后端，不并行维护两条路线 |
| DMA / PCI 接入复杂 | 地址或 BAR 错误、队列永久等待 | T03 起就有所有权与有界失败；T06 定时、T23 故障完整收口；AT03 / AT16 |
| FAT 成功语义不完整 | 成功后重启丢失字节 | T05 独立读盘、T12 / T21 写回故障；AT02 / AT14 |
| 早期 UI 脱离真实数据 | 宿主演示很完整，guest 仍只启动 | M1 强制 AT05，任何默认内存后端或硬编码列表都不能过阶段 |
| 通用对象与框架膨胀 | 反射、任意属性、插件层先于用例 | 具体领域类型优先；T08 / T20 只统一稳定标识与查询投影 |
| FAT 名称或重命名差异 | 大小写碰撞、跨目录行为不同 | T05 实测冻结，T14–T16 双入口共同语义；不隐式改名或越卷 |
| 轮询和长操作阻塞 | 复制中 UI 失去输入 | 分块状态机、有界请求、测量；T15 / T23 / AT18 |
| 事件和旧对象混淆 | 列表不更新、重建文件被当旧文件 | 代次、重查、历史快照；T22 / AT22 |
| 安装误写 | 依赖盘序或源盘排除不足 | T29 白名单式目标识别、空白 / 容量 / 源目标校验、读回；AT20 |
| 中文期望扩大 | 缺字被认为数据损坏 | 文案英文、存储 UTF-8 保真、显示限制明确；AT10；中文输入后置 |
| 治理或多项目切换占据实施 | 大量文档更新却无新的真实 demo | 每批回到 Golden Path；current 简短、日志归档；按每周投入和实测重估 |
| 发布许可不明 | 对外再分发尚需书面授权，固件 / Live / 字体的义务取决于实际组成 | 沿用[许可与来源策略](../governance/licensing-and-sources.md)，依赖冻结时记录来源，T28–T32 核对实际产物与第三方义务 |

### 必须冻结的决定

| 节点 | 冻结内容 | 证据 |
| --- | --- | --- |
| T01 | Rust 候选、目标、QEMU 版本与带版本机器名、宿主路线 | 干净构建与环境清单 |
| T05 | 引导协议、VirtIO transport、FAT / GPT 版本与特性、镜像布局、flush、独立工具、名称语义 | boot-storage 报告与独立读盘 |
| T06–T07 | 单调时间、等待上限、DMA 失败策略、framebuffer 格式和尺寸 | 异常 / 输入 / 裁剪与资源报告 |
| T08–T13 | 最小类型、操作 ID / 状态、事件、基本 UI 映射、第一 demo | 宿主契约与真实 Golden Path |
| T19–T23 | 查询 null / 排序、完整错误、副作用与事件恢复契约 | 边界矩阵与真实 guest 故障注入 |
| T25 | 资源与响应基线 | 固定宿主测量报告；变更须说明依据 |
| T29 | Live 来源、目标识别、部署与校验方法 | 安装正常 / 拒绝 / 中断证据 |

按上表的冻结节点核对 [M0](../records/acceptance/m0.md)、[M1](../records/acceptance/m1.md)、[M3](../records/acceptance/m3.md)、[M4](../records/acceptance/m4.md) 及 [M5](../records/acceptance/m5.md) 对应记录。发生版本、资源或平台变化时，明确受影响的契约和验证范围，保留原始失败结果。后续产品范围见[产品规划](../product-plan.md)。
