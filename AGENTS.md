# RadishRoot 协作约定

本文件为 RadishRoot 启动级长期约束，与 [RadishIntelligence/.github `agent-policy/v1`](https://github.com/RadishIntelligence/.github/tree/main/agent-policy/v1) 对齐，且**单仓完全自包含**（单仓会话启动时无需跨仓读取外部文件）。

## 称呼、语言与基本原则

- 对话开始或结束称呼项目所有者为 `萝卜SAMA`。
- 默认使用简体中文讨论、说明、编写文档与交付总结；代码、路径、类型、协议字段与外部项目名保留原文。
- `docs/` 为正式真相源；产品 / MVP 与专题定义长期边界，当前阶段、顺位与临时停止线只维护在 `docs/status/current.md`。
- 按需读取最少必要文档；通用工程、代码体量、隐私材料、生成物与 UI 规范见[开发规范](docs/development/standards.md)与[协作规则](docs/governance/agent-collaboration.md)。
- 证据分层、绝不编造：严格区分文档检查、宿主测试、模拟界面、真实 QEMU、独立磁盘与安装证据，结论不超过实际证据。

## 任务文档路由

| 任务 | 优先入口 |
| --- | --- |
| 当前阶段、优先级、下一步与停止线 | [当前状态](docs/status/current.md) |
| 产品定位与长期范围 | [产品规划](docs/product-plan.md) |
| 功能设计、架构、UI、任务与验收 | [MVP 规划](docs/mvp-plan.md)及已有对应专题 |
| 编码、类型、UI、文件体量、依赖与工具链 | [开发规范](docs/development/standards.md) |
| 授权、设计先行、分工、资源与交接 | [协作规则](docs/governance/agent-collaboration.md) |
| 验证分层、真实运行与环境失败 | [开发规范](docs/development/standards.md)、[协作规则](docs/governance/agent-collaboration.md) |
| 分支、PR、提交、CI 与回流 | [仓库治理](docs/governance/repository-governance.md) |
| Rulesets 启用与远端读回 | [Ruleset 手册](.github/rulesets/README.md) |
| 许可、第三方材料与家族参考 | [许可与来源](docs/governance/licensing-and-sources.md) |
| 安全报告与协作行为 | [安全报告](SECURITY.md)、[行为规范](CODE_OF_CONDUCT.md) |
| 文档职责、索引与历史入口 | [文档导航](docs/README.md) |
| 文档编写标准、元数据与 A/B/C 同步 | [docs/STANDARDS.md](docs/STANDARDS.md) |

## 协作与推进规则

- **开工先查脏工作区**：先核对分支、上游、暂存区、工作树与未跟踪文件，不覆盖或顺手提交任务外改动。
- **项目生命周期口径**：以 `docs/status/current.md` frontmatter 的 `projectLifecycle` 为准（`active` 持续迭代、`maintenance` 观察维护且不停止迭代、`paused` 外部阻塞暂缓、`frozen` 整仓只读）。**仅 `frozen` 锁定整仓只读**；`maintenance` / `paused` 期间仓库治理、文档维护、缺陷修复与所有者安排的新功能照常推进，且**不得因发布正式版或阶段收口自行切换生命周期**。
- **两级方案确认**：需求明确且不触及架构、契约、安全、依赖或许可边界时，直接实施并完成风险匹配验证。
- **高风险先查证再确认**：遇只读诉求、实质歧义或触及高风险边界时，先完成独立只读查证，再一次性列出方案与待确认项。
- **带建议提问**：遇到无法确定、需要项目所有者决策的事项时，提出问题的同时须附带推荐方案或建议及简短理由。
- **原子工作流包**：未要求提交时只交付本地差异与验证结果；用户可一次授权“精确提交 → 推 `dev` → PR → 合入 `master` → 快进回流 `dev`”整条流。
- **防 AI 噪音**：同一任务已覆盖动作不重复确认；默认不把 push、PR 或部署作为下一步建议反复追问。

## 子代理调度

- 默认由主代理独立完成任务；仅当存在边界清晰、低耦合、可并行或适合独立验证的子问题时，才派发子代理。任务难度本身不是增派子代理的理由，难而耦合紧密的工作由主代理亲自推进。
- 每个子代理只承担一个明确的交付物，派发时说明目标、范围、输出格式和停止条件；需要写文件时，各子代理的写入范围不得重叠。
- 控制规模：简单任务不派；一般任务允许派 1～2 个；确有多个独立子问题时再并行派发 3～4 个，单轮任务最大并发不超过 5 个，如需更大并发可向用户申请增派；非用户明确要求不做多层嵌套。
- 子代理只回传结论、关键证据（文件路径与行号、命令或测试结果）、不确定性和未完成项；不回传原始日志、大段代码和探路过程。
- 主代理负责汇总、决策、写回和最终验收；子代理的结论须核对关键证据后方可采信。

## 操作与授权边界

### 可直接执行

- 本仓只读检索、范围内代码与文档编辑、已批准方案内的常规实现修正。
- 沙盒内风险匹配的仓库治理检查与宿主单元测试。

### 须事前说明并取得当次授权

> 历史会话记录不延续授权；执行前须说明精确目标、版本、副作用、预计时长与清理方式。

- 安装/更新依赖或改 lockfile、下载 SDK 或外部资产。
- 启动长驻服务、GUI、高耗资源 VM 或批量任务（仅操作任务自建资源，记录 PID/VM/端口/路径，结束前默认关闭）。
- 修改系统/全局配置、跨仓写入或执行破坏性操作（删除/批量移动前须解析精确路径）。
- 任何远端写入：`push`、PR、Ruleset、tag、Release、发布或部署。

### P0 不可逾越红线

- **严禁触碰宿主物理盘或用户资料盘**：整盘测试仅针对任务专用虚拟盘，严禁未经明确授权触及宿主物理盘或用户资料盘，严禁对仓库根、用户目录、未解析变量或宽泛 glob 执行递归破坏操作。
- **活动 guest 盘禁宿主并发写**：活动 guest 数据盘不得被宿主同时挂载写入；独立读取前须确认 guest 已退出。
- **DMA 释放前须确认设备已停止**：设备超时不代表 DMA 已结束，释放缓冲区前必须确认设备已停止访问。
- **破坏共享历史与伪造通过**：严禁未经要求自动 `git commit`、以 `rebase` / `reset` / `force push` 重写共享历史、默认跨仓写入，或通过放宽断言、吞异常、占位检查及修改产品代码掩盖故障伪造通过。

## 本项目长期边界与领域红线

- **统一服务边界**：文件管理器与终端共用同一服务；UI 不绕过服务访问文件系统，不用 shell 字符串代替类型化调用。
- **事实与结果诚实**：事实、派生视图、解释与建议分别表达；不推断不存在的底层原因，不伪报写入成功。
- **内核隔离与 `unsafe` 契约**：内核目标与宿主依赖隔离；`unsafe` 必须明确前置条件、所有权、映射、对齐、别名、生命周期、并发与释放责任。
- **真实存储证据**：真实存储、写回与独立读盘证据不能由内存模拟替代；安装、重启与关机验收遵循 MVP 正式契约。
- **合成数据与脱敏**：凭据、私钥、真实个人文件与未授权素材不得进入命令参数、日志、截图、fixture 或提交；测试默认使用合成数据与隔离输出目录。

## Git、验证与高频命令

- **分支与主线**：常态串行直推 `dev`，不自动建临时分支或 worktree；隔离或并行场景统一使用 `agent/<topic>`。`master` 仅经 PR 晋级（`merge`/`rebase`，禁 `squash`），并先回流 `dev` 再继续开发。
- **工程基线与提交卫生**：使用当前用户身份与 Conventional Commits；提交卫生与 AI 署名由 `.githooks/commit-msg` 强制拦截，格式、UTF-8/LF、体量与链接由检查脚本兜底。
- **同步架构图**：文档、实现与配置不一致时先判过期方并收口；模块归属、上下游、阶段或验收状态变化时同批更新[架构与进度图](docs/architecture/architecture-map.html)，每周收工按[同步约定](docs/governance/agent-collaboration.md#架构与进度图同步)复核。
- **单文件体量门禁**：单文件源码与文档体量由 `.radish-size/check.sh`（`.radish-size/policy.tsv`）在 Git 钩子与 CI 强制约束（行数、UTF-8 字节数、最长单行与非空行平均字节数四维硬上限；存量超标文件只许缩小或持平，禁止压成长行规避）。
- **目录结构门禁**：仓库顶层命名、阶段目录边界与禁入杂物由 `.radish-layout/check.sh`（`.radish-layout/policy.tsv`）在 Git 钩子与 CI 强制约束（遵循家族 `layout-policy/v1`）。

```bash
python3 scripts/check-repo.py                                  # 仓库治理、文档链接与架构图检查
python3 -B -m unittest discover -s scripts/tests -v            # 检查器负向回归测试
python3 scripts/sync-architecture-map.py --write               # 同步架构与进度图
env RUSTUP_AUTO_INSTALL=0 cargo xtask check && env RUSTUP_AUTO_INSTALL=0 cargo xtask test --host  # Rust 宿主检查与测试
```

## 入口文件维护

- 仅承载跨任务、跨阶段且启动即生效的长期约束；临时停止线与批次细节归入 `docs/status/current.md` 或专题。
- `CLAUDE.md` 保持指向本文件的精确 3 行指针（`# Claude Code Entry` / 空行 / `See @AGENTS.md`）。
- 根入口硬上限为 `300 行 / 20 KB`；修改后须运行 `python3 scripts/check-repo.py` 验证通过。
