---
maintenance: normative
---

# 内核与设备

在固定平台建立可核对的引导、物理页、PCI / DMA 与输入契约。时钟和设备所有权由本专题定义，存储负责提交块请求。运行时超时处理见[设备故障恢复](operations-recovery.md#t23-块请求超时与离线诊断契约)。

[子专题与任务归属](../mvp-plan.md#kernel-devices) · [验收矩阵](../mvp-plan.md#16-验收矩阵与需求追踪) · [运行记录](../records/README.md)

各 T 小节保留引入时的输入、失败行为和通过条件。后续任务扩展同一能力时按后续契约执行。旧批次的额度和临时限制见[历史记录](../records/environment/slice-history.md)。

## 2 技术选型与版本策略

固定版本、环境与来源以[工具清单](../../tools/boot/manifest.tsv)、[依赖锁](../../Cargo.lock)及[许可登记](../governance/licensing-and-sources.md)为准。没有任何库可以替代内核的资源所有权、地址映射和错误处理设计。

| 层次 | 默认选择 | 适配工作与状态 |
| --- | --- | --- |
| 虚拟硬件 | QEMU x86_64 + q35 + OVMF | 锁定 QEMU 版本、带版本机器名、固件和配置；TCG 为跨平台验收基线 [R1] |
| 引导 | Limine + Rust limine crate | 对齐协议修订；获得内存图与 framebuffer；校验请求是否受支持 [R2] |
| 工具链 | 固定日期 nightly；x86_64-unknown-none | no_std + alloc；提交 rust-toolchain.toml 和 Cargo.lock；日期由 [rust-toolchain.toml](../../rust-toolchain.toml) 锁定 |
| CPU 与内存 | x86_64 + linked_list_allocator | 自建物理页分配与映射策略；预留内核、固件信息、framebuffer 和 DMA 内存 [R3] |
| 磁盘 | virtio-drivers / modern VirtIO-blk PCI | PCI 发现、BAR 映射、总线主控、DMA 分配、地址转换和完成等待 [R4] |
| 分区 | gpt_disk_io | 提供 BlockIo；校验边界、CRC 和主备结构；不实现交互式分区编辑 [R5] |
| 文件系统 | rust-fatfs / FAT32 | 关闭 std 等默认特性；块到字节流适配；固定可编译 release 或 commit [R6] |
| 显示 | framebuffer + embedded-graphics | 实现 DrawTarget；后台缓冲区、文字、图标和控件；软件绘制 [R7] |
| 输入与串口 | PS/2 + pc-keyboard；uart_16550 | 自建 i8042 接入与鼠标协议适配；接入现有扫描码解析 [R8] [R9] |
| 宿主 UI 验证 | embedded-graphics-simulator | 只用于宿主 runner；生产内核不链接宿主窗口库 [R10] |
| 镜像与安装 | Linux 工具环境 + GPT/FAT 工具 | 固定工具版本；复用已有 Linux Live 环境和部署工具，自研薄包装 |
| 构建与测试 | Cargo workspace + xtask + QEMU | 统一入口、超时、退出码、串口事件收集和结果校验 |

### 依赖管理规则

M0 记录每个组件的版本或 commit、许可证、功能开关、目标平台编译结果。Git 依赖必须固定 commit；默认禁止在持续集成中跟随主分支。保留上游许可证和必要声明。

若 FAT、VirtIO 或 Limine 的既定组合失败，先定位接口或工具链问题，再评估版本调整或兼容替代库。替换必须保留相同服务接口和验收用例；不同时维护两套引导或文件系统路线。

T01–T05 的分批实施契约保留各自引入时的范围与证据，不表示后续实现仍停留在该阶段。当前组合以已落地的后续契约补充：T06 已将全程 IF=0 改为初始化后启用定时 IRQ，Exclusive 在短临界区保存 / 恢复 IF，MMIO 映射扩展到 HPET，块请求加入单调时限，默认启动进入持续事件循环。最新运行入口见开发规范，实际阶段及授权见 current。

## 任务契约与通过条件

<a id="t02"></a>

### T02 引导、串口与最小故障停止

[任务、前置与证据](../mvp-plan.md#t02-引导串口与最小故障停止)

**通过条件：**连续 10 次进入内核；协议不支持时明确停止；保留固件、内核和 framebuffer 区域，错误不导致无信息重启。

#### T02 本批实施范围与验收

本批接续 T01，已按明确授权实现 UEFI 开发镜像、串口及引导事实校验；不进入 T03 内存分配 / PCI / DMA 或文件系统。实际配对为 Limine 12.9.4、limine 0.6.5（base revision 6）、uart_16550 0.9.0 及其必要 bitflags 2.13.2；默认 / 可选依赖 features 均关闭，版本由 Cargo.lock 及 tools/boot/manifest.tsv 固定。具体来源与摘要见环境及许可记录。

- **引导与存储边界：**沿用 1 GiB GPT raw、128 MiB FAT32 ESP、剩余 DATA 分区；只在任务独占目录创建普通文件，使用既有锁定 Debian 工具镜像。ESP 放置 BOOTX64.EFI、内核、limine.conf 及必要第三方声明；DATA 保持空。此时没有内核磁盘写入或正常关机能力。
- **内核输入：**声明并保留 Limine request markers、base revision、内存图、framebuffer、HHDM、内核物理地址与栈请求。单核、禁用中断、不回收 bootloader / 固件 / 内核 / framebuffer 内存、不重建页表。协议提供的映射与对象生命周期属于引导交接前提；显式检查必要响应、修订、数量、整数溢出、区域覆盖、framebuffer 几何与像素布局。
- **串口与失败：**复用 uart_16550 的非阻塞发送接口，有界轮询输出阶段和稳定错误码；未满足输入要求时不得打印成功。panic 保留串口诊断并 cli / hlt 停止；不启用堆或无界串口等待。成功只表示完成 T02 引导校验，随后同样受控停止。
- **宿主入口：**扩展既有 xtask 的 image、run --serial、test --vm；镜像生成 / QEMU 参数、素材校验与日志由同一实现负责，不复制另一套版本表。所有材料按哈希识别；每次运行使用全新固件变量副本与独占日志。锁定 QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU、512 MiB，禁用网络和自动重启，单次启动上限 60 秒；资源退出后保留证据。
- **验收：**同一正常候选连续 10 次从全新变量存储启动，串口报告真实内存图、内核 / framebuffer 区域和校验成功；独立检查启动序列、成功事件唯一性及目标身份。另用隔离的故障候选覆盖协议不支持、缺必要响应、无效 framebuffer 和 panic；注入必须明确标识，复用生产校验路径，不篡改真实基线产物或把宿主测试当 guest 证据。

<a id="t03"></a>

### T03 最小内存、PCI 与 DMA 所有权

[任务、前置与证据](../mvp-plan.md#t03-最小内存pci-与-dma-所有权)

**通过条件：**识别固定磁盘；分配对齐且不落保留区；非法范围拒绝；请求未确认结束不能释放缓冲区，M0 即有有界失败停止。

#### T03 本批实施契约

接续 T02 提交 63e2193。本批交付页分配、固定堆、PCI / BAR 映射和实际 virtio-drivers Hal 适配；不提前实现块读写、flush、GPT / FAT 或图形。延续单 BSP、IF=0、TCG / q35 / 512 MiB 和受信 Limine 映射交接。

- **物理内存：**仅从真实内存图的 usable 完整 4 KiB 页分配；低 1 MiB 额外保留，固件 / 引导器 / 内核 / framebuffer / 已有页表不回收。固定 512 MiB 地址上界和有界分配记录；连续页和 2 的幂对齐显式检查，越界 / 零长度 / 未知释放 / 重复释放 / 耗尽返回错误，不能回退到保留区。
- **映射与堆：**使用已验证 HHDM 访问 usable RAM；检查当前四级页表与物理地址，页表修改只用于已识别 PCI BAR 的独立 MMIO 窗口，使用 device 所需禁缓存属性并 flush TLB，不对任意地址加偏移冒充映射。固定堆从已记账的连续页建立，使用 linked_list_allocator；分配 / 释放与中断边界明确，无动态增长或备用堆。
- **PCI：**在固定 q35 的 root bus 0 扫描配置空间，识别 modern VirtIO-blk 的 vendor / device / class，拒绝多个候选；在关闭解码 / bus master 时探测 BAR 大小并恢复寄存器，检查 32 / 64 位、溢出、页对齐及与 RAM / 保留对象冲突。能力列表有界且检查循环 / 截断，映射范围限定于已核对 BAR，随后交给实际 PciTransport。该版本上游 Drop 含无界复位循环，适配层用 ManuallyDrop 保有对象并执行有界复位，成功 / 失败都保留 MMIO 映射到停止；不执行无界 Drop。
- **DMA：**独立记录分配、共享、提交、完成、隔离与释放状态；只有完成或确认设备停止后才可回收。超时只进入隔离，保留页及原缓冲区所有权；未知 token / 方向 / 尺寸不匹配拒绝。Hal 回调无法返回结构化错误的情况进入有串口原因的停止，不返回假地址。share 使用已登记连续 RAM 或专用 bounce 区，不假定任意 slice 物理连续；unshare 只允许未提交的取消、已完成或已确认设备停止。T03 不提交真实块 IO，因此设备 DMA 完成与复位的硬件验收留给 T04，当前通过真实 HAL 分配 / 映射与同一状态机负向用例验证边界。
- **验证：**宿主验证保留区、对齐、复用、耗尽、溢出、PCI / capability 坏输入及 DMA 不能提前释放；裸机验证页 / 堆读写、固定磁盘识别、BAR 映射、HAL 分配 / 共享往返及注入停止。沿用 xtask，正常启动回归和 T03 故障用例均有串口事实，不以宿主模拟替代真实设备发现。只读 1 GiB 专用开发盘，单次 60 秒，结束回收任务资源。

**已引入的精确依赖：**x86_64 0.15.5（仅 instructions）、linked_list_allocator 0.10.6（关闭 use_spin，以项目单核守卫管理）、virtio-drivers 0.13.0（关闭默认功能）；复用 bitflags 2.13.2。必要传递包为 bit_field 0.10.3、const_fn 0.4.12、rustversion 1.0.23、volatile 0.4.6、enumn 0.1.14、log 0.4.34、safe-mmio 0.3.2、thiserror / thiserror-impl 2.0.21、zerocopy / zerocopy-derive 0.8.63、proc-macro2 1.0.107、quote 1.0.47、syn 2.0.119 / 3.0.9、unicode-ident 1.0.27。版本与 registry 校验值已核对，按明确授权下载 / 更新 lockfile 并完成 T03 VM 验证；实际解析没有超出集合，既有包与全局工具链未升级。

**unsafe 与资源责任清单：**

| 入口 / 资源 | 前提、所有权与释放 |
| --- | --- |
| Exclusive / 固定堆 | 单 BSP、IF=0；原子 try-lock 防重入，不无界自旋；1 MiB 堆来自独占 usable 页并永久保留，分配以原 layout 释放 |
| HHDM / 页表 | Limine 受信映射保持有效；已有页表逐页检查属于 bootloader-reclaimable 且不回收；新页表页独占、清零后发布，永久保留；MMIO 窗口无旧映射或 HHDM alias，PCD/PWT 与 PAT entry 3=UC、NX 明确核对 |
| PCI 配置 / BAR | 仅操作选定的 00:02.0；BAR 探测前关闭解码 / bus master，恢复 BAR 后仅开 memory decode、禁 INTx；范围 / capability 校验失败立即 halt |
| MMIO / PciTransport | HAL 仅发放已核对 BAR 的非重叠范围；适配层保留映射和 claim 到 halt；状态复位最多轮询 100,000 次，绕过上游无界 Drop；当前没有 DMA 队列 |
| DMA RAM / bounce | 分配记录与代次防重复释放；share 期间调用者保留原缓冲独占和生命周期；Prepared 可取消，InFlight / Quarantined 拒绝 unshare 及原分配释放；超时保留全部页到停止，禁止重叠共享；真实完成 / 复位后回收留 T04 验证 |

<a id="t06"></a>

### T06 异常、时钟与单核事件循环

[任务、前置与证据](../mvp-plan.md#t06-异常时钟与单核事件循环)

**通过条件：**页错误 / 分配失败可诊断；队列溢出有策略；中断不做文件 I/O；设备超时隔离并保留必要 DMA 资源；不能因普通非法输入崩溃。

#### T06 实施契约与验证方案

2026-10-25，方案先提交为 `5a52758`，随后按用户确认的中断 ABI 特性与 VM 额度实现并验证。以下维护当前实施契约，实际结果与失败修复见第 2.17 节。范围限固定 QEMU 单核平台；T07 输入 / 绘制、T08 文件服务、T09 shell、T12 电源及完整 AT16 响应性留各自任务。

**实现接入与启动顺序**

- 沿用 kernel / xtask，无新 crate。纯时限、队列、统计与输入校验规则放 kernel lib，硬件异常 / 时钟接入放裸机模块；继续复用 platform_memory、Exclusive、block_driver 和同一 VM 编排。需要从 BAR 映射中提取共同的 MMIO 范围 / 页表验证能力，不能再造绕过冲突检查的 HPET 映射入口。
- `_start` 保持 IF=0：先安装不依赖堆的早期异常 IDT，再验证 T02 交接；建立 T03 内存后安装本内核 GDT / TSS、独立 double-fault IST 栈及最终 IDT，完成时钟 / 中断控制器初始化，最后才允许外部 IRQ。准备期间失败只诊断并停止；早期 IDT 之前的故障只能由宿主观察，不能保证任意坏栈可诊断。
- 默认启动先完成既有只读存储探测，再进入持续事件循环。T04 READY 变为正常路径的中间标记；事件循环实际处理多个定时唤醒、验证时间推进与计量后才发布 T06 READY。boot-test 的 T02–T05 独立用例保留各自终态，已进入设备路径的用例须使用同一时限实现；T06 模式只通过既有白名单进入。
- 默认保留现代 VirtIO 轮询、禁用设备 INTx；仅开启定时 IRQ。所有 IRQ 不分配内存、不打印串口、不访问文件 / 块服务、不获取可能被主流程持有的锁；只更新定长事件 / 状态及完成中断应答。主流程 PCI CF8/CFC 成对访问、队列索引与账本修改使用短临界区；不把整段轮询、格式化或文件 IO 包在 cli 中。

**异常与内存失败**

- 至少覆盖 CPU 异常向量的合法处理签名，重点诊断 page fault、general protection、invalid opcode、double fault；保留 vector、error code、RIP / RSP / RFLAGS，页错误另外记录 CR2 和访问属性，double fault 使用独立 IST。栈页 / guard 映射必须验证，不复用可能耗尽的普通栈；不动态分配异常栈。
- 致命异常、panic 与不可恢复的全局分配失败走统一紧急串口：不取普通锁、不依赖堆或时钟，限制总输出字节与每字节轮询，重入只输出最短标记后 cli / hlt。分配失败记录请求大小、对齐及最近已提交的计量快照，注明快照可能滞后；不在分配器锁内重新读取分配器。
- 普通非法名称 / 范围 / 队列请求返回类型化错误；可恢复的分配使用 fallible 接口。验证全局分配失败必须实际取得分配拒绝并进入分配失败处理，不靠直接打印预设 FAIL。致命路径不 unwind、不执行 FAT / VirtIO Drop、不返回到可能被 DMA 引用的栈帧之外；保留全部未确认停止的设备资源。

**时钟与唤醒**

- 单调时间使用固定平台 HPET 主计数器；8259 PIC 重映射到 0x20 / 0x28，8254 PIT channel 0 约 100 Hz 仅负责 IRQ0 唤醒，其他硬件 IRQ 保持屏蔽。HPET 不启用 comparator 中断和 legacy replacement，避免接管 PIT 路由。单核 PIC 模式显式关闭并读回 IA32_APIC_BASE 的 enable 位，拒绝 x2APIC 模式；固定平台已经真实验证，不以 IRQ 次数换算真实经过时间，也不猜测 qemu64 的 TSC 频率。
- 用既有 Limine 0.6.5 的 RSDP request，在已要求的 base revision 6 下按 HHDM 虚拟地址处理；验证 RSDP、XSDT 和 HPET 表的签名、校验和、长度、地址范围。只读解析必要表，不执行 AML；单表上限 64 KiB、根表上限 256 项，所有物理表访问先确认在允许的已映射内存区间。缺响应、重复 / 冲突 HPET、非 System Memory 地址、映射冲突或不支持的计数器直接失败，不扫描猜测固定地址或静默改用其他时钟。
- 只接受 64 位计数器和有效 period；一致性读取采用有界高 / 低 / 高采样，避免拆分读取跨低位回绕。启动时验证推进，之后只读计数，不重置；用 checked / 扩展整数计算 boot 内 elapsed_ns / deadline。后退、算术溢出、读取不一致或持续不推进分别报错，未知时间不能返回 0。该时间是 guest 单调时间，不是 UTC、FAT 实际日期或跨重启 ID。
- 有界等待使用双重边界：请求为 2 秒、复位 100 毫秒，并保留现有请求 2000000 次 / 复位 100000 次总轮询上限作为独立保险；先触发次数上限时明确报 PollBudgetExhausted，不谎称真实超时。每次等待检查时钟有效性；时钟停滞检测另有连续相同读数上限，固定为 100000 次，不能将同一 tick 的单次重复读当故障。这些数值集中在 runtime_contract 并已实测，调整必须保留旧失败证据。
- 空闲循环原子地检查待办并执行 sti / hlt，避免检查与休眠之间丢失唤醒；已有待办则继续工作。PIT 丢失且 CPU 已休眠时不能靠同一 CPU 保证诊断，宿主 60 秒监控负责报告无进展；CPU 整体停滞也不能承诺由 guest 自救。

**事件、设备所有权与计量**

- 使用固定容量 64 的类型化 FIFO，满时保留旧项、丢弃新项并对种类计数，计数饱和并标记饱和；不覆盖未消费数据。TimerWake 单独合并为 pending 标志，时间从 HPET 读取，避免高频 tick 挤满队列；设备完成与关键失败留在设备自身状态中，不依赖可丢弃事件传递。每轮最多取 16 个事件，然后处理定时 / 设备状态，不能无界清空队列饿死其他工作。
- T06 补齐同步块请求的有界等待；等待期间允许定时中断，但不得重入同一设备或从等待内部递归执行文件操作。后续长文件任务的切片调度由 T13 / 后续文件操作任务实现，T06 不能据此宣称完整 UI 响应性通过。
- used 完成、响应状态和 flush 成功仍逐项确认；正常停止仍须 status=0、bus master 关闭后释放。请求时限 / 轮询保险 / 时钟异常发生在提交之后时，沿用 T04 Quarantined 状态并原地停止，拒绝释放和复用，保存原始借用缓冲与 DMA bounce / queue。失败发生在提交前时才允许按明确所有权回收；不以错误返回跨出仍被设备访问的栈帧。计时重构不得调用上游可能无界等待的析构。
- MemoryStats 保留 total_bytes、tracked_bytes、allocated_bytes、scope，按范围分别报告：物理帧的 total_bytes 只表示已校验内存图中 Usable 字节，tracked_bytes 表示当前分配器实际纳管的完整页（仍限 1 MiB–512 MiB），allocated_bytes 表示其中当前已分配帧；差值分别是未纳管与纳管空闲。该 scope 明确不等于整机 RAM，保留区 / 固件 / 未知容量不推断为空闲。
- 堆另报固定堆容量及实际分配占用，物理帧侧已包含整段堆页，两者不相加；页表、DMA 和隔离资源计入所属物理分配，静态内核 / IST 栈标为该统计范围之外。计量更新跟随真实分配 / 释放结果；失败不改变已分配值。快照在短临界区复制，展示时不持锁。以上保留现有 1 MiB 堆与帧追踪边界，不顺带扩大内存配置。

**验证与实际通过标准**

先完成宿主规则测试、fmt / check / 严格 clippy、宿主与 no_std 编译、dev / release 最终链接及 ELF 检查，再进入经授权的 VM。宿主覆盖 ACPI 截断 / 错误长度 / 校验和 / 地址溢出、时钟转换与回绕 / 不推进、双重等待边界、FIFO 顺序 / 溢出 / tick 合并、统计分母 / 失败不增量，以及异常日志解析器的缺字段、重复终态和伪成功拒绝。真实 IRQ / 页表 / DMA 行为不能由这些测试替代。

| T06 VM 用例 | 注入与独立期望 |
| --- | --- |
| 正常循环 | 默认 release 只读启动，实际 IRQ 唤醒后主循环处理至少 100 次；HPET 时间推进且无后退；临时屏蔽 IRQ 的有界区间内 HPET 仍推进；结束前记录帧 / 堆快照与真实计数，不仅检查 READY 文本 |
| page fault | 访问经页表核对的未映射测试页，真实进入向量 14；CR2、错误码、预期故障 RIP 与 ELF 符号对应；无正常终态 / 自动重启 |
| double fault | boot-test 使 page-fault gate 不可用后触发页错误，验证真实向量 8 在独立 IST 执行，串口输出受控；不是直接调用 handler |
| allocation failure | 独占测试实际耗尽固定堆 / 超出可分配块，验证全局失败入口及请求参数；不得破坏分配账本或在 handler 再分配 |
| queue overflow | 主流程暂停消费后注入 65 个普通事件，64 个按序保留、1 个拒绝且计数正确；另验证重复 TimerWake 合并；恢复后继续处理合法事件 |
| clock stalled | 启动后在 boot-test 停止真实 HPET 计数，PIT 保持唤醒；有限读取内报告时钟失效，无成功终态；本用例未提交 DMA |
| invalid input | 通过现有 FAT 名称验证入口提交非法分量，明确拒绝且设备提交计数不变；随后合法事件仍被主循环处理。未有 shell / FileService，不能宣称其错误恢复已验收 |
| request timeout | 向专用只读 DATA 副本提交真实块请求并隐藏完成观察；测试配置提高次数保险以确保 2 秒时限先触发，记录 elapsed 与原因；保留 / 拒绝释放 / 拒绝复用的 DMA 账本可核对。宿主结束 guest 后全盘只读比较，不能声称设备物理延迟 |
| missing HPET | 本次 QEMU 使用 hpet=off，启动明确报告不支持 / 缺失时钟，不进入 READY；其他用例固定 hpet=on，禁止 fallback |

所有注入只在 boot-test 白名单启用，正常 release 不接受故障模式。host / guest 使用同一用例定义与结构化状态，但通过期望由宿主独立检查；page fault / double fault / OOM 要求真实机制触发。`test --vm --runtime-only` 复用完整套件的同一用例函数，与已有分组参数互斥；本轮定向尝试首例失败后转入最终全套验证，九类均在最终全套中覆盖，不声称定向组曾完整通过。按模式选择终态：正常 / T06 必须等 T06，旧用例保留既有终态；提前退出、超时、缺诊断和意外 panic 均失败，预期致命停止只能判该故障测试通过，不能判产品正常运行。


设计依据：[Intel HPET 1.0a](https://www.intel.com/content/dam/www/public/us/en/documents/technical-specifications/software-developers-hpet-spec-1-0a.pdf) 用于计数 / 寄存器边界，[ACPI 6.5 表结构](https://uefi.org/specs/ACPI/6.5/05_ACPI_Software_Programming_Model.html)用于只读表验证，[Limine 协议](https://github.com/Limine-Bootloader/limine-protocol/blob/trunk/PROTOCOL.md)用于 RSDP 地址语义（实现仍锁定现有协议与 crate），[x86_64 0.15.5 IDT](https://docs.rs/x86_64/0.15.5/x86_64/structures/idt/index.html)用于 ABI 特性边界。以上支持设计边界；固定 QEMU 的实测证据独立保留在验收报告。

<a id="t07"></a>

### T07 键盘鼠标与 framebuffer 基础

[任务、前置与证据](../mvp-plan.md#t07-键盘鼠标与-framebuffer-基础)

**通过条件：**QEMU 中按键、文本、移动和左键正确；尺寸、stride、像素格式与裁剪有验证；后台缓冲区不越界。

#### T07 实施契约与验证方案

2026-10-25 确认方案，2026-10-29 基于 `e1b72f4` 实施并完成本地验证。以下维护实际实施契约；失败尝试、资源与证据见环境清单第 2.18 节。T07 交付可操作的输入 / 显示基础校验页及同视图宿主 runner；真实文件列表、完整双面板、shell、模态窗口、滚动条与电源分别留 T08–T13 及后续任务。AT07 只能登记本批基础子项，不能整体勾选。

**接入、所有权与可见结果**

- 保留既有 kernel / xtask 分层。纯 Surface / 像素格式、输入事件、校验页状态及绘制放 kernel lib 的同域模块，裸机模块只负责 framebuffer / i8042 / PIC 接入；新增 host-runner workspace 包依赖同一视图，不复制控件行为。先按职责拆分现有 runtime 接入点，不能把输入、绘图和验证全部堆进当前 runtime.rs。
- `boot::Facts` 保留经过 T02 验证的 framebuffer 描述与地址，不能稍后绕过校验重读一个无界像素切片。复用 Limine 的现有 framebuffer 映射，验证物理范围、虚拟地址和可写映射；不把设备内存纳入 Frames，不另建不同缓存属性的别名，也不把任意物理地址直接强转成 RAM 引用。
- 默认只读存储探测后初始化显示 / 输入并进入同一事件循环；T06 的真实 tick、时钟、计量与异常验证仍成立。旧 T02–T06 独立用例保留原终态；正常路径的 T06 READY 在 T07 建立后只是中间证据。正常 release 不接受测试白名单注入。
- 基础页使用英文，明确标题为输入与显示校验，显示真实尺寸 / 格式、色块、ASCII 字形、带边框的有限文本输入区、指针位置及左键状态。提供两个可聚焦目标，以点击 / Tab 改变焦点、Enter 激活计数、Esc 清除校验页当前输入；不伪装成已经可用的文件管理器。文本区最多 128 字节，超限拒绝并显示文字状态，已有内容保留；UTF-8 展示遇到缺字用占位，原始值不改写。
- 样式集中映射第 5 节的 background / surface / text / muted / border / focus / accent / success / warning / error，先使用既有 Workbench 方向。指针、焦点与错误同时有形状 / 文字差异；使用 embedded-graphics 内建 ASCII 6×10 字体，800×600 以上为 10×20；已在 QEMU 与 SDL 窗口核对可读性，不下载独立字体或外部图标包。

**framebuffer、DrawTarget 与内存边界**

- 继续要求 RGB、32 bpp、三个互不重叠的 8 位通道；不得默认内存一定是 BGRA 或 pitch=width×4。地址、pitch×height、像素偏移和缓冲区容量都使用 checked 运算；T02 保留既有交接验证，T07 再检查渲染资源上限。后台使用紧密排列的规范 RGB 像素，present 按实际 mask 打包，只写每行可见 width×4 字节，行尾 padding 保持不变；有对齐证明才用宽写，否则逐字节 volatile 写设备映射。
- 1024×768×4 的后台缓冲区为 3145728 字节，超过当前 1 MiB 堆。通过既有 Frames 增加明确的 Surface 分配用途及单一所有者，直接预留、清零并持有页面；堆仍为 1 MiB。渲染上限为 4194304 像素 / 16 MiB，外加两页边界哨兵和按页取整；超限或实际分配失败返回明确错误，不缩小尺寸后假装全屏成功。基线后台分配为 768 页，连同前后哨兵共 770 页；哨兵是越界检测，不称硬件 guard。
- 分配账本更新放在短临界区，数 MiB 清零、渲染、拷贝均在锁外且允许定时 IRQ。Surface 不可复制，slice 不得长于所有者生命周期；所有读写结束才可释放，正常运行期间持有。物理页计量包含后台缓冲区，单独报告可用像素字节 / 实际页占用，不与堆再相加。任一初始化失败仅释放已经证明没有引用的本次 RAM 分配，保持旧 DMA 所有权边界。
- DrawTarget 的逻辑坐标有符号，负坐标、四边越界及矩形端点溢出先裁剪 / 拒绝，不能先转 usize。背景、文字、光标都画入后台；先完整重画再 present，不做未测量的局部刷新或直接擦写前台光标。只有状态变化置 dirty，静止时不每 tick 重画；每轮最多一次有界整帧，处理完本轮输入后绘制，记录耗时但不据此声称 AT18 达标。
- 基线请求 1024×768，另验证真实 800×600。实际尺寸从响应读取，布局按可用区域裁剪；小于 320×240、超过渲染上限或不能安全映射时保持串口诊断并受控停止，不继续危险绘制。该停止属于明确的不支持状态，不能计为图形成功。

**PS/2 初始化、IRQ 与输入语义**

- 固定 q35 的 i8042 双端口，选择键盘 Scan Code Set 2、关闭控制器翻译、US 104 布局；pc-keyboard 只接收 i8042 已组成的字节，不重复执行 GPIO 级 PS/2 位解码。鼠标复位为标准三字节、ID=0、1:1 缩放 / stream 模式，T07 不启用滚轮协商或 USB 输入。
- HPET / IDT 就绪后，在 PIC 屏蔽键鼠 IRQ 的阶段完成控制器禁用、有限清空输出、配置读写与读回、自检 / 端口检查、设备 reset / ACK / BAT、键盘扫描集设定与查询、鼠标身份确认及启用。ACK / RESEND 按目标端口和事务阶段解释，AUX 状态用于分流；回复不能误当普通输入。只写必要控制位，不使用可能改变 A20 或重置机器的输出端口命令。
- 普通控制器 / ACK 等待上限 100 ms、设备 reset 1 s、整个初始化 3 s；另设每步 100000 次轮询保险。RESEND 最多重发两次；真实超时、次数耗尽、意外回复、parity / timeout 状态分别记录阶段与端口。失败屏蔽输入 IRQ 并保留串口原因；显示已安全建立时显示 Input unavailable，不能打印 T07 READY。没有隐藏的轮询键盘 fallback。
- 最后在现有 PIC 模式开放 IRQ1、IRQ12 及 slave cascade IRQ2，保留 IRQ0；slave IRQ 应答先 slave 再 master。ISR 每次最多读取 32 个现成字节，记录来源 / 错误位到固定 256 项 raw FIFO，然后应答；不等待 ACK、不分配、解码、打印、绘图或调用服务。剩余待收字节由主循环的有限补读处理，避免达到 ISR 批量上限后因缺新边沿而永远搁置。
- 原始 FIFO 采用单 BSP 中断生产、主循环关中断短批量取出的明确封装，复用已有队列纯规则；不能无保护共享普通 Queue，也不能让 ISR 获取被打断流程的锁。主循环每轮最多解码 64 个 raw 项，再将类型化 Key / Text / PointerMove / PointerButton / InputReset 送入现有 64 项事件队列，每轮最多消费 16 项。容量、每轮限额、计数饱和和最大等待均集中定义。
- 按键保留按下 / 重复 / 释放与 modifiers；可打印文本只在合适的按下 / 重复时产生，释放不重复输入。Shift / Caps 的文本结果、扩展码、方向键、Backspace / Tab / Enter / Esc 和 Ctrl / Alt 组合独立验证；不把控制组合偷偷转换为普通字符，不承诺 IME / 中文输入。
- 鼠标按包首同步位、符号及 overflow 位校验，正确处理负位移、Y 方向和左键边沿；坐标用扩大类型累加后夹到 [0,width−1] / [0,height−1]。移动不能丢失按钮变化或跨按钮边沿重排；光标整体裁剪，边角无越界和拖影。
- 丢失 raw 字节、非法协议序列或类型化队列溢出不能只丢掉 release 后留下粘键 / 拖动。锁存独立于满队列的 InputReset 状态、计数并显示错误，清除修饰键 / 按钮 / 捕获，禁止从丢失区间补造字符或点击；主循环最多一次有界重初始化，失败则输入离线。恢复验证先释放宿主按键再发新序列；丢失事件不是正常无损输入。局部可判定的无效包在完整丢弃并重新同步后才恢复解码。

**依赖版本与引入边界**

| 已引入组件 | 放置与特性 | 影响及核验边界 |
| --- | --- | --- |
| embedded-graphics `=0.8.2` | kernel lib / shared view，default-features=false | no_std 绘图、DrawTarget 与内建字形；上游 MIT OR Apache-2.0。新传递依赖包括 graphics-core、az、byteorder、float-cmp、micromath 等，按最终 lock 精确列出 |
| pc-keyboard `=0.9.0` | 内核输入纯解码，关闭非必要特性 | 上游 MIT OR Apache-2.0；已按该版本 API 适配并在固定 nightly 验证 |
| embedded-graphics-simulator `=0.8.0` | host-runner 默认无 SDL，显式 gui 特性启用 with-sdl | 上游 MIT OR Apache-2.0；新增 image（上游仅启用 PNG）/ base64，GUI 引入 sdl2 0.38.0 和 ouroboros 等；不得进入裸机依赖图 |
| serde_json `=1.0.154` | 仅 xtask，默认 std，不启用 preserve_order 等可选能力 | 用结构化 JSON 校验 QMP 及 T09 串口命令结果，避免手写宽松 JSON parser；新增宿主依赖闭包须登记，不能让 xtask 继续被描述为 std-only |
| sdl2 `=0.38.0` | host-runner 可选直接依赖，仅 gui | 用户另行批准从既有传递闭包显式列入，以原始事件保留 Esc / FocusLost；无额外版本或系统安装 |
| 已安装的原生 SDL 兼容层 | sdl2-compat 2.32.72 → SDL3 3.4.16，仅宿主动态链接 | 已核对 sdl2-config / 安装收据 / 库摘要，并完成真实 SDL 窗口交互。通过单次子进程的精确链接路径复用，不改 shell / 全局库路径，不启用 bundled、静态打包或安装 CMake |

依赖引入范围包括精确直接版本、功能开关、必要传递闭包、lockfile 增量和许可材料；T07 已执行授权与结果见[验收记录 §2.18](../records/acceptance/m1.md#218-t07-图形输入与窗口验收)，后续授权及停止线统一见[当前状态](../status/current.md#已确认范围与停止线)。实施时在隔离缓存中解析并登记必要传递包的精确版本、来源和校验值，再核对新增锁项与目标依赖图；已确认范围内直接推进，不重复审批。不得更新现有无关锁项；出现额外直接包、非必要传递包、系统安装或超出预算时先说明差异。字形保留精确 crate 内字体来源与声明，不能只用 crate 总许可代替字体核对；原生兼容层的本地兼容证据不扩大为其他平台支持，新的链接或事件语义失败须报告，不能自动安装 SDL2 Classic 或迁移宿主图形栈。

**验证入口与判定**

已建立 `ui --host`（无窗口输出）、`ui --host --gui`（交互窗口）、`run --gui`（QEMU Cocoa）及 `test --vm --graphics-only`及按同一用例选择的 `--graphics-cases CASE,...`；均由 xtask 同一编排管理。host-runner 默认关闭 SDL，普通 check / host 测试与 CI 可验证无窗口共享视图；GUI 构建 / 运行单独明确记录，不能在缺 SDL 时跳过后仍宣称 GUI 通过。宿主包不进入裸机构建，CI 现有 check / test 分派包含无 SDL 的 host-runner；远端实际 Actions 未在本批运行。

- 宿主先验证纯几何 / 像素转换 / padded pitch、负坐标 / 极限尺寸、前后哨兵、独立计算的色块像素和至少一组字形行；input fixture 覆盖 make / break / repeat / modifiers、ACK 交错、鼠标负值 / 溢出 / 重同步、队列丢失后的 reset 与合法恢复。容量拒绝不增加分配值，重复绘制后计量稳定；共享视图相等不能替代独立像素期望。
- VM 自动交互走任务私有 Unix QMP socket，不开 TCP / VNC / 网络。xtask 有界解析 greeting / capabilities / reply ID / error / 异步事件，消息上限 64 KiB、单回复 3 s、整个用例 60 s；`input-send-event` 注入键盘、相对鼠标和按钮，经真实 PS/2 链路到内核，不能直接向应用塞“已解码输入”。正常序列按 guest 已处理计数推进，防止测试注入本身制造未声明的设备溢出。
- 以 QMP screendump 导出实际扫描输出 PPM，记录尺寸、帧代次和 SHA-256；用独立像素断言检查角点 / 色序 / 裁剪 / 光标旧位置恢复，并与同一状态的宿主渲染对照。静态像素不能只由 guest 自报 CRC 判定。T07 READY 只证明初始化及首帧；交互用例还须等预定输入状态和对应帧更新，不能提前结束。正常 release 不等待测试器命令才能工作。
- 补一轮有窗口的 QEMU Cocoa 和宿主 SDL 校验，检查真实窗口内键盘 / 相对指针、焦点切换、左键释放、字形可读性和截图；关闭全局键盘抓取，不改系统辅助功能权限。QMP 硬件交互与 Cocoa 前端 / 人工观察分开记录，后者未完成时明确保留缺项，不能以 headless 截图充当窗口交互通过。

| 九类 T07 定向用例 | 机制与通过条件 |
| --- | --- |
| 正常 1024×768 | 同一 release 页面接受实际键盘 / 鼠标；Shift / Caps 文本、Tab / Enter、左键、四边夹取和光标移动符合预期；状态与真实屏幕对应，磁盘保持只读 |
| 真实 800×600 | 通过本次 Limine 配置请求，必须读到实际 800×600，不能靠修改描述冒充切换；页面重排 / 裁剪与输入边界一致 |
| Surface 分配失败 | boot-test 将本次 Surface 可用分配范围限制到不足请求，真正调用 fallible 分配并拒绝；无 framebuffer 写入、账本无泄漏，不能直接打印预设 FAIL |
| 错误 Surface 描述 | 对真实响应的局部副本注入非法 pitch / 范围，构造阶段拒绝；记录零写入，原响应及其他内存不改动。其他格式组合由宿主纯测试覆盖，不冒充 QEMU 实际输出 |
| PS/2 回复超时 | 发真实初始化命令后隐藏预期 ACK 的观察，触发明确时间 / 次数失败，IRQ 屏蔽且无 READY；不声称设备物理故障 |
| 损坏输入流 | boot-test 在 raw 边界插入带标记的非法扫描码 / 鼠标包，验证 reset / 计数 / 无伪字符点击，随后真实 QMP 输入恢复；不冒充硬件发送坏包 |
| 输入队列溢出 | 测试暂停 raw 消费，QMP 分批发实际按键直至 raw FIFO 确认满并拒绝；恢复后 InputReset，无粘键 / 按钮残留，新合法输入仍可处理。设备层未到达字节与软件丢弃分别计数，不假称总输入无损 |
| 绘制边界 | 在真实后台上绘制四边负坐标与越界图元，哨兵及非目标字节不变、实际屏幕符合独立裁剪期望；宿主额外覆盖非紧密 pitch / RGB-BGR，不修改物理 framebuffer 几何伪造格式 |
| 连续重画与输入 | 至少 100 次真实输入驱动状态 / 帧变更，tick 继续推进，后台页 / 堆计量稳定，dirty 清除后不持续重画；仅记录耗时，不宣称完整 AT18 或长文件任务响应通过 |

最终候选改变默认启动 / IRQ / 内存与 runner，须重放既有 39 次及独立存储核验：10 次正常覆盖 T07 首帧，其中至少一次完成上述正常交互；再加 8 个独立 T07 用例，共 47 次。定向组和全套复用同一定义。破坏实际截图的一个关键像素、删除输入释放 / reset 证据、伪造或重复 READY 的副本都必须被验收器拒绝。保留源码 / 锁 / ELF / 字体与依赖身份、配置 / VARS、QMP 往返、串口、状态 / 图像、独立报告和清理记录；缺项标注，不放宽阈值或只更新 golden 图掩盖失败。


候选与接口依据：[embedded-graphics 0.8.2](https://docs.rs/crate/embedded-graphics/0.8.2)、[pc-keyboard 0.9.0](https://docs.rs/pc-keyboard/0.9.0/pc_keyboard/)、[simulator 0.8.0 的 SDL 特性](https://docs.rs/crate/embedded-graphics-simulator/0.8.0/features)、[serde_json 1.0.154](https://docs.rs/crate/serde_json/1.0.154)、[SDL 兼容层说明](https://github.com/libsdl-org/sdl2-compat)、[QEMU 11.1.2 i8042](https://github.com/qemu/qemu/blob/v11.1.2/hw/input/pckbd.c)及[PS/2 实现](https://github.com/qemu/qemu/blob/v11.1.2/hw/input/ps2.c)、[QMP 输入与屏幕导出](https://www.qemu.org/docs/master/interop/qemu-qmp-ref.html#input)。上游文档和本机库存在性只支持方案，固定版本解析、许可归档和本地实际验收见环境清单第 2.18 节，不据此扩大其他宿主或真机支持。

## 19 参考资料与实施入口

以下沿用 2026-10-13 初始规划所核对的官方入口，本次主要重排产品与工程计划，未重新进行组件版本兼容验证；`latest` / 主分支链接仅用于发现资料，不能用作最终版本锁。实现时按实际 release / commit、功能开关、许可和目标测试冻结。

[R1] QEMU System Emulation  系统模拟、机器类型、TCG、虚拟设备和 GDB 调试。

[官方资料](https://www.qemu.org/docs/master/system/introduction.html)

[R2] Limine 与 Rust 协议绑定  引导程序、GPT/FAT 支持及内核启动接口。

[官方资料](https://github.com/Limine-Bootloader/Limine)

[R2a] limine crate  请求、响应和协议修订检查。

[官方资料](https://docs.rs/limine/latest/limine/)

[R3] x86_64 crate  CPU 寄存器、描述符表和页表相关基础设施。

[官方资料](https://docs.rs/x86_64/latest/x86_64/)

[R3a] linked_list_allocator  基础堆分配器。

[官方资料](https://docs.rs/linked_list_allocator/latest/linked_list_allocator/)

[R4] virtio-drivers  裸机 VirtIO 驱动、HAL 与 DMA 接口。

[官方资料](https://docs.rs/virtio-drivers/latest/virtio_drivers/)

[R5] gpt_disk_io  基于 BlockIo 的 no_std GPT 读写接口。

[官方资料](https://docs.rs/gpt_disk_io/latest/gpt_disk_io/)

[R6] rust-fatfs  FAT 文件系统与 no_std 功能配置。

[官方资料](https://github.com/rafalh/rust-fatfs)

[R7] embedded-graphics  no_std 图形绘制和 DrawTarget 接口。

[官方资料](https://docs.rs/embedded-graphics/latest/embedded_graphics/)

[R8] pc-keyboard  PS/2 扫描码与键盘布局解析。

[官方资料](https://docs.rs/pc-keyboard/latest/pc_keyboard/)

[R9] uart_16550  串口基础设施。

[官方资料](https://docs.rs/uart_16550/latest/uart_16550/)

[R10] embedded-graphics-simulator  宿主图形交互和视图验证。

[官方资料](https://docs.rs/embedded-graphics-simulator/latest/embedded_graphics_simulator/)

[R1]: https://www.qemu.org/docs/master/system/introduction.html
[R2]: https://github.com/Limine-Bootloader/Limine
[R2a]: https://docs.rs/limine/latest/limine/
[R3]: https://docs.rs/x86_64/latest/x86_64/
[R3a]: https://docs.rs/linked_list_allocator/latest/linked_list_allocator/
[R4]: https://docs.rs/virtio-drivers/latest/virtio_drivers/
[R5]: https://docs.rs/gpt_disk_io/latest/gpt_disk_io/
[R6]: https://github.com/rafalh/rust-fatfs
[R7]: https://docs.rs/embedded-graphics/latest/embedded_graphics/
[R8]: https://docs.rs/pc-keyboard/latest/pc_keyboard/
[R9]: https://docs.rs/uart_16550/latest/uart_16550/
[R10]: https://docs.rs/embedded-graphics-simulator/latest/embedded_graphics_simulator/
