# ADR 0003：候选 A 首项采用诊断导出

日期：2026-12-20（Asia/Shanghai）。状态：首轮实现与固定 QEMU / TCG 主路径复核已完成，失败矩阵待做。

## 背景

第一 MVP 的 M0–M5 已在固定 QEMU / TCG 环境完成本地验收。现有系统已经拥有结构化的 `system`、`memory`、`disks`、`volumes`、`inspect`、`operations` 和 `explain` 事实入口，但这些结果还没有形成可保存、可复核的单一诊断材料。

产品规划中的候选 A 允许在第一 MVP 完成后，依据真实使用问题选择有限范围。候选 B 需要真实第三方应用需求，候选 C 需要目标平台和驱动可行性证据。当前先选择与 RadishRoot 核心价值直接相连、并能复用现有服务契约的诊断导出作为 A1。

## 决定

1. A1 以“当前启动的诊断快照导出”为首个候选 A 能力。导出内容来自同一份 FileService、状态查询和操作记录，不建立第二套事实来源。
2. 终端和工作台的终端入口共用同一类型化服务入口。UI 不直接访问文件系统，导出文件也由 FileService 创建，不能拼接 shell 命令或绕过写回、权限和失败状态。首轮实现复用工作台已有终端入口，暂不增加专用按钮。
3. 诊断包只包含状态与操作元数据。范围包括启动身份、版本、运行环境、内存范围、磁盘与卷状态、保留操作记录、阶段事件计数、首错、最后完成阶段、已知副作用和持久化确定性。默认不包含文件正文、原始块数据或未要求的二进制内容。
4. 导出快照在提交导出操作前采样。导出自身的操作记录不递归写入快照，结果中明确记录导出操作 ID、快照启动身份和记录淘汰计数。
5. 输出使用版本化 UTF-8 JSON。字段顺序、空值、未知状态、记录不完整和错误对象都有稳定表示。格式正确但目标文件已存在时拒绝，覆盖必须由显式参数触发。
6. 导出成功不等于所有历史完整。存在被淘汰的操作或事件时，包保留 `complete=false`、淘汰计数和覆盖范围，不能静默补造记录。无法序列化、超过资源预算、卷只读、卷离线或写回失败时返回结构化错误，并保留真实阶段和副作用。
7. A1 首轮验收固定在现有 QEMU / TCG 和独立 FAT 读盘。真实硬件、其他宿主、网络上传、远程诊断服务、回收站、版本存储、中文输入法和用户态隔离不进入本项。

## 首轮实现接口

首轮实现沿用共享命令注册表，拟增加一个只读预检加显式写入的命令族：

```text
diagnose export <path>
diagnose export --overwrite <path>
diagnose export <path> <boot-hex:sequence>
diagnose export --overwrite <path> <boot-hex:sequence>
```

默认导出当前启动保留的全部诊断记录。提供操作 ID 时，包额外标记该记录为关注对象，仍保留状态快照和完整性字段。参数、路径、对象身份和覆盖意图先预检，预检失败不产生文件操作。

## 诊断包契约

顶层至少包含以下字段，实际字段名在实现前冻结为一份 schema：

| 区域 | 内容 | 边界 |
| --- | --- | --- |
| `schema` | schema 名称与版本 | 版本变更必须同步验收与说明 |
| `session` | `boot_id`、版本、runtime、导出操作 ID | 只描述当前启动 |
| `memory` | 已校验范围、跟踪字节和分配字节 | 未知值保持 null |
| `disks` / `volumes` | 身份、容量、只读、flush、挂载和首错 | 不导出原始块内容 |
| `operations` | 保留操作、阶段、结果、错误、部分副作用和持久化状态 | 淘汰由计数与 `complete` 表示 |
| `events` | 阶段事件覆盖和淘汰计数 | 不补造缺失事件 |
| `scope` | 过滤范围和采样时刻 | 采样时刻不是持久化证明 |

首轮冻结的顶层顺序为 `schema`、`session`、`memory`、`disks`、`volumes`、`operations`、`events`、`scope`。`schema` 使用 `radishroot.diagnostic` 与整数版本 `1`。`session` 记录 `boot_id`、产品版本、`runtime`、预分配的 `export_operation_id` 和可选的 `focus_operation_id`。`memory` 未配置计量时为 `null`，已配置时按 `MemoryStats.scope` 顺序列出 `total_bytes`、`tracked_bytes` 和 `allocated_bytes`。`disks` 与 `volumes` 保持数组形式，缺失对象为空数组，卷首错使用 `failure_operation_id`。`operations` 与 `events` 都包含 `complete`、`evicted` 和 `records`。`scope` 固定包含当前 `generation`、`contents_included=false` 和 `sampled_before_export=true`。诊断包上限复用 `services::MAX_BYTES`，为 64 KiB。

操作记录沿用 `radishroot.command.v1` 已有的阶段、错误、副作用和持久化字段投影。快照在服务提交导出请求前生成，因此 `export_operation_id` 会写入包，而该次导出记录不会出现在同一包的 `operations.records` 中。

## 首轮实现与宿主验证

- `diagnose export <path>`、显式 `--overwrite` 以及可选关注操作 ID 已加入共享命令注册表。
- 诊断 JSON 由 `kernel/src/shell/diagnostic.rs` 在 64 KiB 有界缓冲内生成，再通过 `FileService::CreateText` 或 `OverwriteText` 写回。
- 已覆盖首次导出、未授权覆盖拒绝、显式覆盖、关注操作、ForeignBoot、快照不含文件正文和导出自身不递归进入快照。
- `cargo +nightly-2026-10-13 xtask test --host` 已通过，包含 63 项 xtask、无窗口 host-runner，以及 146 项 kernel 测试通过、1 项既有 AT06 测试按契约忽略。
- 固定 QEMU / TCG 的 `t09-diagnostic` 主路径已通过。8 个 T09 场景包含新建、冲突、显式覆盖、关注操作和 `operations`，独立 FAT 工具与独立 JSON 解析均通过，`report.json` 和 `focused.json` 分别为 4839 / 6317 字节，未出现 `hidden-value` 文件正文，DATA 外区域未变。报告正文由独立工具读回，避免把超出串口单行预算的完整 JSON 重复编码进回复。
- 只读、离线、非法路径、资源上限、历史淘汰、写回失败矩阵和专用工作台动作仍待定向验收，因此暂不把 A1 标为完整候选验收完成。

## 验收边界

- 终端和工作台对同一请求得到相同 schema、字段、错误码和副作用。
- 新建导出文件经 guest 成功写回后，由独立 FAT 工具读回并用独立 JSON 解析器核对字段、顺序、字节数和 UTF-8。
- 已存在目标、未授权覆盖、非法路径、只读卷、离线卷、对象不存在、ForeignBoot、记录淘汰和资源上限均有失败或明确不完整证据。
- 导出操作不把自身重复写入包，导出失败不报告完整成功，原有操作记录仍可查询。
- 包中不出现文件正文、未请求的块数据或宿主真实目录。源、目标、启动身份、镜像摘要和运行目录写入验收报告。
- 首轮不宣称真机、其他宿主、网络传输、远端 CI 或对外发布支持。

## 后果

A1 可以直接复用现有状态和操作记录，先验证诊断材料是否足以支持问题复盘，再决定是否进入中文显示 / 输入、回收站或版本能力。新增的 schema、资源预算和文件写回契约需要独立测试、工作台接入和候选验收。没有 A1 的实际使用证据，不把候选 A 的其他方向自动拆成实现任务。

## 后续动作

1. 在固定 QEMU / TCG 中补齐非法路径、只读、离线、资源上限、历史淘汰和失败写回矩阵。
2. 保持独立 JSON / FAT 校验，补充失败包的 `complete`、淘汰计数和副作用边界核对。
3. 根据真实 A1 使用反馈决定是否增加工作台专用动作，再决定 A2 的中文显示 / 输入或其他有限范围。
