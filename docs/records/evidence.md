---
maintenance: living
---

# 候选身份与验收原件索引

结论限定于对应运行。检查报告可读性、重新校验产物和重跑验收分别记录。原始材料在受控本地目录，Git 检出只提供复核入口。完整场景与失败过程见[分阶段记录](README.md)。

## M5 内部交付

| 身份 | 运行与记录 | 证据范围 |
| --- | --- | --- |
| `2e57e8f` | [§2.72](acceptance/m5.md#272-t32-cocoa-两窗实体键鼠复验)，由 `9615439` 记录 | 旧基线的 Cocoa 两窗观察 |
| `9615439` | [§2.73](acceptance/m5.md#273-t32-当前提交候选自动复核与交接刷新)、[§2.75](acceptance/m5.md#275-t32-当前候选-cocoa-原生窗口复验续做)、[§2.76](acceptance/m5.md#276-t32-当前候选最终交付审查) | 固定 QEMU / TCG 自动矩阵、安装、安装后 AT21 和 Cocoa。人工续验由 `6568f4a` 记录 |
| `3093a40` | [§2.74](acceptance/m5.md#274-t32-当前候选交接包刷新)，由 `d2c30d6` 记录 | 独立交接包与空白报告，不能拼入上行 |

### 2026-12-27 本地可达性复核

- `target/acceptance-b0c74x4e-final/acceptance-report.md` 的 24 行结论与 FR 关联可读。原始空表在 `target/acceptance-b0c74x4e/`。报告中的规划摘要与 `git show 9615439:docs/mvp-plan.md` 的 SHA-256 一致。后续整理文档时保留该历史摘要。
- §2.73 明列的 18 个目录均可读到 `steps.txt`，其中包括两次未进入人工检查点的失败和一份旧基线观察。部分自动场景在报告中仅以简称出现，尚缺逐场景到原件的完整索引。两份交接包各自的 `manifest.json` 来源和 `SHA256SUMS` 文件摘要与 §2.73、§2.74 相符。本次未重算整盘摘要。
- **原路径缺失**。§2.75 的三次失败与一次成功均位于同一临时副本，该副本已无法从原路径读取。涉及 AT05、AT07、AT22 人工部分。保留 §2.76 的当时结论与失败记录，其他原件副本待确认。若交付要求复核原件，先找回同候选副本并核对身份与摘要，缺失则明确标阻塞，另行授权补验。不能用旧基线、其他包或报告文字替换原件。
- M0 [§2.16](acceptance/m0.md#216-m0-干净候选补验与本地收口) 的临时克隆原路径同样不可达。`evidence/m0-replay-20261025-87d099d/` 仍有报告与摘要清单，未据此推断大盘或全部原件可用。

## 候选 A

下表按运行目录内 `steps.txt` 对应的 Git 命令和 `007.stdout`、`008.stdout` 核对。当时都有未提交差异，后续提交只用于追溯实现。相同路径清单不能证明源码逐字节相同。

| 场景 | 运行基线 / Git 状态行数 | 实现提交 | 本地记录与限制 |
| --- | --- | --- | --- |
| [A1 主路径](acceptance/candidate-a.md#277-候选-a-a1-诊断导出主路径真实复核) | `a3a1aae` / 23 | `13adb95` | `target/xtask-27867-1797755352398676000-0/`，8 例串口，独立 JSON 两份为 4839 / 6317 字节，宿主结束来宾 |
| [A1 失败](acceptance/candidate-a.md#278-候选-a-a1-诊断导出失败矩阵真实复核) | `b86243c` / 9 | `686f193` | `target/xtask-59783-1797765152295942000-0/`，6 例。写回失败保留部分写入和 FAT 异常 |
| [A2 原入口](acceptance/candidate-a.md#280-候选-a-a2-工作台动作入口与前置拒绝复验) | `4d02352` / 12 | `a31f563` | `target/xtask-17517-1797767955477529000-0/`，只读 DATA 的 AT07，早于类型化改造 |

2026-12-27 核对上述三份运行记录的成功终态及两个导出文件的长度和顶层字段。未重启来宾，未重新读取虚拟盘。按[候选 A 计划](../planning/candidate-a.md)判定各验证层。

新增的 [A2 类型化请求宿主复验](acceptance/candidate-a.md#a2-类型化请求宿主复验)基于 `7969740` 和工作树差异。它与上表的原入口来宾记录分开保留。

2026-12-29 的两批记录均以 `9ea3917` 加工作树差异为基线，12 个代码与脚本文件摘要一致。两批原件均于当日复核可读。

- [A2 专项工具与宿主验证](acceptance/candidate-a.md#a2-专项工具与宿主验证)位于 `target/xtask-33228-1798544908561673000-0/`，保留宿主输入结果、两份内存 FAT 报告和摘要。
- [A2 可写来宾与独立读盘](acceptance/candidate-a.md#a2-可写来宾与独立读盘)位于 `target/xtask-39403-1798545289114298000-0/`，保留工作树清单、引导源盘、DATA 副本、串口、QMP、17 张画面与独立读回。核对时区分宿主和来宾各自的启动 ID 与报告字节。

[A2 失败展示与恢复宿主复验](acceptance/candidate-a.md#a2-失败展示与恢复宿主复验)使用 `93bf9d0` 加 7 个 Rust 文件差异。2026-12-29 复核 5 个运行目录和 release ELF 摘要，未复用上一批的来宾结论。

[A2 FileSync 专项工具与宿主验证](acceptance/candidate-a.md#a2-filesync-专项工具与宿主验证)基于 `a0213c0` 加 13 个源码与脚本差异。`target/xtask-88092-1798547557590301000-0/` 保留 `a2-filesync-host.log` 和 `steps.txt`。该轮仅以合成测试复核盘面判据。

[同一源码的 FileSync 来宾与故障残留](acceptance/candidate-a.md#a2-filesync-来宾与故障残留)位于 `target/xtask-1340-1798548185532980000-0/`。保留 `review-worktree.sha256`、`steps.txt`、串口、QMP、13 张画面、源盘、故障副本及两次 DATA 提取件。`review-offline.txt` 补充核对未引用簇和目录项。该次关机被拒，宿主回收后独立读盘。

[A2 只读卷与输入边界专项宿主验证](acceptance/candidate-a.md#a2-只读卷与输入边界专项宿主验证)基于 `bd91d99` 和工作树差异，原件在 `target/xtask-22965-1798549099532320000-0/`。保留 `review-source.sha256`、`a2-readonly-host.log` 与 `steps.txt`，仅限宿主。旧 AT07 未覆盖本次只读导出拒绝和整盘核对。

[A2 只读卷来宾与输入边界复核](acceptance/candidate-a.md#a2-只读卷来宾与输入边界复核)沿用上项源码。原件目录 `target/xtask-33093-1798549401870691000-0/` 保留工作树清单、源盘和专用副本、串口、QMP、18 组画面与步骤、独立 FAT 读回。补充复核见 `review-offline.txt` 和 `review-glyphs.txt`。

[A2 启动首错专项宿主验证](acceptance/candidate-a.md#a2-启动首错专项宿主验证)基于 `e4dbe9a` 和工作树差异。`target/xtask-62898-1798550565439758000-0/` 保留 `review-source.sha256`、`a2-no-volume-host.log`、`a2-mount-failure-host.log` 和 `steps.txt`。该批只运行宿主验证。

[A2 启动首错来宾与故障副本复核](../records/acceptance/candidate-a.md#a2-启动首错来宾与故障副本复核)沿用上项源码。`target/xtask-75240-1798550984626267000-0/` 保留工作树清单、源盘和两张故障副本、补丁、串口、QMP、22 组截图与步骤。退出后复核见 `review-offline.txt` 和 `review-screens.txt`。

[A2 历史与容量专项宿主验证](../records/acceptance/candidate-a.md#a2-历史与容量专项宿主验证)的 `target/xtask-95244-1798552400951571000-0/` 保留 `review-source.sha256`、`a2-capacity-host.log` 与 `steps.txt`。两个会话共享内存 FAT 服务。该批只运行宿主验证。

[A2 历史与容量来宾与独立读盘](acceptance/candidate-a.md#a2-历史与容量来宾与独立读盘)沿用上项源码。`target/xtask-9444-1798552953578525000-0/` 保留 `review-worktree.sha256`、`steps.txt`、串口、QMP、9 组截图、源盘与可写副本。画面及两端回复复核见 `review-screens.txt`，离线逐字节比对及 FAT 复核见 `review-offline.txt`。

## 新增与迁移

1. 每个验收批次在对应记录中保留完整候选、工作树差异身份、运行命令和版本、启动 ID、完整运行目录、输入及产物摘要。列明独立工具、退出结果、失败副作用、重跑与未验范围，关联任务和 AT。
2. 在移除临时副本前，核对原件、摘要清单及长期留存位置。只归档已授权、脱敏、可验证的证据，镜像和原始日志留在受控目录。记录最后复核日期及可达性，保留失效路径的历史上下文。
3. 迁移前后比较 `docs/` 与 `evidence/` 内可扫描文本的完整运行名集合。另核对报告、活动进程、跨目录副本和只在 HTML 中出现的引用。缺少有效引用不表示材料可以销毁。参见[留存与清理](../development/delivery.md#运行材料留存与清理)。
