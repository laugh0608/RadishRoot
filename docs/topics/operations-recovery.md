---
maintenance: normative
---

# 操作解释与恢复

本专题定义真实状态、可解释错误、记录保留与故障后的可用能力。底层设备负责停止或隔离，展示层不能推断未取得的事实。候选 A1 承接[诊断快照与导出](../adr/0003-diagnostic-export-candidate-a.md#诊断包契约)。

[子专题与任务归属](../mvp-plan.md#operations-recovery) · [验收矩阵](../mvp-plan.md#16-验收矩阵与需求追踪) · [运行记录](../records/README.md)

各 T 小节保留引入时的输入、失败行为和通过条件。后续任务扩展同一能力时按后续契约执行。旧批次的额度和临时限制见[历史记录](../records/environment/slice-history.md)。

## 4 结构化数据与错误契约

| 契约 | 最小字段 | 规则 |
| --- | --- | --- |
| FileEntry / FileRef | volume_id、path、kind、size_bytes、generation | 文件大小为整数，目录大小为空；引用携带卷与代次，使用前重新验证 |
| VolumeInfo / DiskInfo | id、capacity_bytes、read_only、mount_state、flush_support | 从真实驱动与挂载状态读取，未知字段为空并标明范围 |
| MemoryStats | total_bytes、tracked_bytes、allocated_bytes、scope | 已统计与未知范围分开，不把未统计内存当作可用 |
| OperationRecord | boot_id、operation_id、request_kind、target、stage、status、error | 有限内存记录；事件累积形成视图，不能反过来改写执行事实 |
| TypedResult | schema、records、truncated | 值支持字符串、整数、布尔、空值；字节数保持数值类型；结果有容量上限 |
| CommandRequest | command、typed_args、context | 命令注册表声明参数、输出字段、是否修改数据；先校验再执行 |
| OperationEvent | boot_id、operation_id、seq、stage、status | 事件有序、关联到同一操作；时间使用启动后单调时钟 |
| SystemError | code、stage、object、cause、partial_effect | 保留底层错误来源；不知道原因时明确 unknown；记录已产生的副作用 |
| ChangeEvent | volume、paths、generation、operation_id | 成功修改或部分修改后通知；订阅者检测版本缺口后重新查询 |

### 具体类型优先

`SystemObject` 不作为万能属性字典落地。共享对象引用使用有穷枚举或明确结构，命令注册表声明具体输入与输出 schema。`TypedResult` 只承担公共展示和查询投影，底层服务保留领域类型；不为任意动态字段、插件注册和反射建立首版框架。

文件引用不是 FAT inode 身份承诺。卷代次变化后重新查询路径，不能把同路径的新文件当作旧对象；终端历史保留快照，定位时提示失效或要求用户重新选择。对象 ID、操作 ID、错误码的角色分开。

解释视图分别显示“已知事实 / 未知信息 / 可采取的动作”。建议重试不等于操作已经恢复；没有底层依据时不推断权限、磁盘损坏或数据完整性。

### 命令结果不等于打印文本

普通 `ls` 返回一页文件记录。串口回复保留 `name`、`kind`、`size_bytes` 和 `reference.path`，工作台从同一引用绘制路径列。目录大小为 null，界面显示为横线。T19 的查询投影从这些领域值生成列，其中 `path` 取规范绝对路径。

查询契约示例为 `ls /data | where kind == "file" | select name,size_bytes`。`where` 比较单个字段与字面量，`select` 接受有序字段列表，`sort` 接受一个字段及方向。null 仅支持相等或不等判断，升降序均置后。等值记录保留原顺序，字符串按 UTF-8 字节序比较。未知字段、类型不匹配和超限必须报明确错误。可执行范围见 [T19 任务状态](../mvp-plan.md#t19-查询-schema-与-where--select--sort)。

首版管道只接受查询和变换命令，修改类命令单独执行。所有阶段先完成参数和 schema 校验；查询结果超限采用显式报错；目录列表另用分页，不允许悄悄返回看似完整的查询结果。

### 操作状态机

Created → Validating → Running → Flushing → Succeeded。任何阶段均可进入 Failed，并记录最后成功步骤、错误步骤及 partial_effect；只读操作不进入 Flushing。

“Succeeded”只有在该操作要求的文件系统写回与块设备 flush 完成后才发布。取消长操作暂不承诺；运行期间允许查看状态。磁盘满导致目标文件只写入一部分时，必须显示已写字节数和目标是否保留。

### 记录与稳定性

操作事件先写入有上限的内存环形缓冲区，并输出到专用调试通道；第一阶段不要求跨重启保存。事件被淘汰时保留缺失提示。常规日志、命令输出和机器可读测试事件应区分通道或采用明确帧格式。

## 任务契约与通过条件

<a id="t20"></a>

### T20 真实系统状态与对象查询

[任务、前置与证据](../mvp-plan.md#t20-真实系统状态与对象查询)

**通过条件：**状态与设备 / 分配器实际值匹配；未知值不写成零；查询能进入对象或相关操作详情；没有 UI 私有状态源。

#### T20 状态与对象查询契约

`system`、`memory`、`disks`、`volumes` 单独执行或作为 T19 只读管道源，结果沿用有序 `schema` 和 `records`。状态在提交时采样，查询保留目录、文件选择、分页游标和服务操作序号。

| 源 | 列（默认顺序） | 枚举和事实来源 |
| --- | --- | --- |
| `system` | `name`、`version`、`boot_id`、`runtime` | 当前 RadishRoot 会话一行。构建版本来自 workspace 包，启动身份来自共享服务，`runtime` 表示 `kernel` 或 `host`。 |
| `memory` | `scope`、`total_bytes`、`tracked_bytes`、`allocated_bytes` | 按 `usable-frames`、`heap` 两行报告实测范围。宿主缺少 guest 分配器时三列数值均为 null。帧统计的分母限已校验 Usable 字节，堆页已计入物理帧。 |
| `disks` | `id`、`scope`、`capacity_bytes`、`read_only`、`flush_support`、`mount_state` | 枚举 FileService 后端管理的 `managed-data-disk`，使用 GPT 磁盘 GUID 和块设备实际容量及能力。整盘的挂载列为 null。引导设备及其 ESP 在此枚举范围之外。 |
| `volumes` | `id`、`disk_id`、`capacity_bytes`、`read_only`、`flush_support`、`mount_state`、`failure_operation`、`gpt_primary_issue`、`gpt_backup_issue` | 枚举 FileService 的 DATA 卷。读取 GPT 分区身份、容量、组合后的只读策略及实时服务状态。`unchecked` 表示未完成挂载核验，`ready` 表示服务可使用，`offline` 表示停止提供文件请求。导致离线的操作 ID 已知时随卷保留。GPT 问题列提供对应副本的结构错误，副本有效时为空。 |

`inspect system`、`inspect memory <usable-frames|heap>`、`inspect disk <id>` 和 `inspect volume <id>` 返回对应的一行当前状态。对象 ID 沿用 32 位十六进制字节投影，磁盘与卷身份按参数类型区分。格式正确但不存在的对象返回 `ObjectUnavailable`。`inspect operation <boot-hex:sequence>` 复用 `explain` 原详情及启动身份校验。离线卷的 `inspect` 可通过工作台 Details 打开同一失败操作，串口可用 `failure_operation` 查询同一记录。记录被淘汰时沿用已有的不可用提示。`inspect` 单独执行，状态和对象查询的回复不创建新操作。

宿主验证全部对象与管道入口、未知计数、卷的 `unchecked → ready → offline` 与首错身份。AT24 在固定 QEMU 中以只读和可写专用 DATA 核对驱动值，在卷错误场景复核可诊断状态和原错误。实际证据按设备配置、堆与帧采样范围分别留存。

<a id="t21"></a>

### T21 失败阶段与部分修改解释

[任务、前置与证据](../mvp-plan.md#t21-失败阶段与部分修改解释)

**通过条件：**创建和覆盖中途失败分别显示已写字节、目标状态与持久化是否确定；未确认的副作用标未知；UI / 终端一致且刷新已改变目录。

#### T21 写入失败与目标状态契约

- `written_bytes` 计文件写入接口已返回的负载字节，不计 FAT 元数据或未确认的途中写请求。`created` 和 `target_truncated` 记录已完成的创建或截断步骤。立即失败回复与 `inspect operation` 保留相同的原始原因、失败阶段、最后完成阶段与副作用。
- 有修改迹象而目标目录项尚未通过文件同步时，`partial_effect.target_state` 为 `unknown`。文件同步完成后为 `present`，表示该阶段确认了目标目录项。`persistence` 为 `confirmed` 需要完整写回和最终设备 flush；任一步失败时，本次修改的持久化为 `unknown`。原有副作用字段保留。
- 目录快照按实际变更事件失效。卷离线后的列表刷新明确失败，工作台仍可按原操作编号查看详情。宿主在 guest 退出后独立核对目标路径、声明长度、可读内容或结构异常。独立读盘所得事实与 guest 当时的确认范围分别记录。
- 满卷材料独立核对可分配簇，空间不足和单挂载 Stream 操作预算按真实原因区分。写入、文件同步和最终 flush 的显式注入只用于专用 DATA，记录注入层与失败阶段。失败后复验正常关机和重启被拒，以及状态查询仍可执行。

<a id="t22"></a>

### T22 代次、事件缺口与记录淘汰

[任务、前置与证据](../mvp-plan.md#t22-代次事件缺口与记录淘汰)

**通过条件：**丢弃事件后恢复一致；重命名、删除或同路径重建不把旧引用当当前身份；第 257 条记录触发有界淘汰且明确提示。

#### T22 保留与恢复契约

- 操作记录沿用启动身份和单调序号。M3 的记录数上限从 32 扩为 256，记录持有的路径按实际缓冲区容量合计，受额外的 128 KiB 上限约束。达到任一上限时先淘汰最早的可淘汰记录，电源状态机保留其原操作。阶段事件与变更历史仍分别受 128 条和 32 条约束。记录读取不产生新操作。`operations` 返回当前保留的完整清单和累计淘汰数，无法分配完整清单时返回 `ResourceLimit`。
- `explain`、`inspect operation` 和工作台详情通过同一记录查询区分 `OperationEvicted`、`OperationUnavailable` 和 `ForeignBoot`。仍可取得的记录保留原状态，以独立计数提示阶段事件的淘汰，不补造缺失的阶段。终端旧结果保持原快照。
- 未观察的代次在 32 条变更历史外时，文件区重新查询当前目录第一页，有缺口提示及新的查询操作号。重查期间的新事件合并到该轮缺口恢复。提示区分正在重查、已恢复和重查失败。没有完整旧事件时不推断原变更目标。旧分页游标按原代次拒绝，重命名、删除与同路径重建沿用 T18 的旧引用语义。

<a id="t23"></a>

### T23 长操作响应与设备故障收口

[任务、前置与证据](../mvp-plan.md#t23-长操作响应与设备故障收口)

**通过条件：**复制和故障期间可查看状态；超时不提前复用 DMA；只读 / 满卷 / GPT / FAT 异常在真实 VM 或明确标识的注入点有证据；无无限卡死。

#### T23 块请求超时与离线诊断契约

- 文件服务接管后，已发布的唯一 VirtIO 请求继续使用既有的 HPET 时限和轮询次数预算。等待失败先隔离原请求和队列，保留首错。确认设备状态读回为零并关闭 PCI bus master 后，丢弃未完成请求的 bounce 数据，释放已停止设备的 DMA 和队列，永久停用该设备。文件服务收到原错误并将 DATA 标为离线，后续文件请求和正常电源操作显式被拒。系统、内存、卷与原操作详情仍可查询。
- 复位确认失败时保留 DMA、队列及调用栈，记录复位失败和原始请求原因后受控停止。已提交请求的超时不承诺副作用为空。既有单独存储注入用例保留隔离停止证据。T23 可独立注入隐藏完成观察及隐藏复位确认，均以任务专用盘真实发布请求。
- 复制的协作分块、复制期间可见的进度与目录，以及 GPT / FAT 故障矩阵分别取证。M4 的固定负载时延验收见 AT18。

#### T23 复制协作与查询契约

- 来宾的 `cp` 和工作台文件区复制使用同一 FileService 操作。受理后保留原 ID，单次 FAT 挂载仍拥有源和目标。每接受最多 4096 字节，就交还一次有界的工作台和 COM1 输入处理机会。复制命令在原操作终态返回结果。后提交的诊断可以先返回，`command_id` 仍按提交顺序分配。活动进度来自 FAT 接受的负载字节，`operations` 和 `inspect operation` 查询同一记录。
- 复制期间继续提供不访问磁盘的状态及诊断查询，文件区继续显示最近一次目录快照。新的磁盘访问、电源请求和第二份复制在接触后端之前以 `Busy` 拒绝。复制失败继续锁存首错和已知部分修改。直到文件、卷、卸载和最终 flush 都完成，才发布成功及新目录引用。

#### T23 GPT / FAT 故障后查询契约

- GPT 仅有一个副本有效时，使用已验证的磁盘与分区身份，只读访问 DATA。工作台标出降级及副本错误，工作台和 COM1 的卷查询都报告错误副本及原结构问题。
- GPT 结构错误导致布局无法确认时，普通启动在确认设备停止后提供工作台和 COM1 的系统、内存及操作查询。首次 DATA 请求保留挂载阶段的原 GPT 错误，文件区可直接打开该操作。磁盘与卷枚举为空，原始设备能力仍保留于启动探测。后续 DATA 及正常电源请求显式报离线。读取 GPT 时发生的块设备 I/O 错误仍走启动存储故障路径。
- GPT 有效但 FAT 无法挂载时，保留磁盘与卷身份，卷状态为 `offline`，并指向原 FAT 错误的操作。两个诊断入口均可查看该记录以及系统与内存；离线诊断保持数据原样，等待宿主结束任务专用虚拟机。

本项为 AT18 提供复制期协作基础，空闲与复制期的正式输入测量由 [T25](installation-lifecycle.md#t25) 在 M4 执行。
