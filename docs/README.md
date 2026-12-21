# 正式文档导航

`docs/` 是 RadishRoot 的正式文档源。默认先读当前状态，再读任务需要的专题；不要求每轮任务重读全部历史。

| 文档 | 唯一职责 |
| --- | --- |
| [当前状态](status/current.md) | 实际能力、当前阶段、下一步与临时停止线 |
| [架构与进度图](architecture/architecture-map.html) | 单文件离线导图，按模块或任务查阶段、直接依赖、实现与证据；[同步约定](governance/agent-collaboration.md#架构与进度图同步) |
| [产品规划](product-plan.md) | 产品定位、用户价值、长期演进与家族关系 |
| [MVP 规划](mvp-plan.md) | [五个大专题及子专题地图](mvp-plan.md#capability-map)、[状态来源](mvp-plan.md#planning-state-sources)；第一阶段 FR 范围、架构、UI、M0–M5、任务与 AT 验收的实施基线；工程与引导边界见 [T01 实施契约](mvp-plan.md#t01-实施契约与验证入口)、[T02 实施范围](mvp-plan.md#t02-本批实施范围与验收)、[T03 实施契约](mvp-plan.md#t03-本批实施契约)、[T04 实施契约](mvp-plan.md#t04-本批实施契约)、[T05 实施契约](mvp-plan.md#t05-本批实施契约)、[T06 实施契约](mvp-plan.md#t06-实施契约与验证方案)、[T07 实施契约](mvp-plan.md#t07-实施契约与验证方案)、[T08 实施契约](mvp-plan.md#t08-实施契约与验证方案)、[T09 实施契约](mvp-plan.md#t09-实施契约与验证方案)、[T10 实施契约](mvp-plan.md#t10-实施契约与验证方案)、[T11 实施契约](mvp-plan.md#t11-实施契约与验证方案)和 [T12 实施契约](mvp-plan.md#t12-实施契约与验证方案) |
| [开发规范](development/standards.md) | 工程风格、工具链、版本、测试与文档组织。含 [M1 演示入口](development/standards.md#t13-m1-自动演示入口)、[Cocoa 人工清单](development/standards.md#t13-cocoa-人工演示入口与清单)、[M2 自动文件工作流](development/standards.md#t18-自动演示与独立读盘)、[共享查询预检与执行](development/standards.md#t19-共享查询预检与执行)、[GPT / FAT 故障验收](development/standards.md#t23-gpt--fat-故障查询)及 M4 的[资源循环](development/standards.md#t25-at17-资源循环与压力验证)、[输入响应](development/standards.md#t25-at18-空闲与复制期输入测量)和[同盘关机](development/standards.md#t25-at21-同盘关机与隔离中断)，以及 M5 的[发行打包与单盘启动](development/standards.md#t28-发行打包与单盘启动)、[离线安装与目标保护](development/standards.md#t29-离线安装与目标保护)、[安装失败与独立启动](development/standards.md#t30-安装失败与独立启动验收)、[安装后 AT21](development/standards.md#t32-安装后-at21-同盘关机与隔离中断) |
| [内部候选操作与交接](development/delivery.md) | 从干净检出到构建、校验、离线安装和工作台操作，含故障恢复、[报告入口](development/standards.md#t31-内部候选交接)、[文档提交后的候选核对](development/delivery.md#文档提交后的候选核对)和[许可边界](governance/licensing-and-sources.md#t31-内部交付材料核对) |
| [开发环境清单](development/environment.md) | 本机工具证据、精确安装候选、工具镜像构建入口与分层验证方法，含 [T28 镜像与启动证据](development/environment.md#266-t28-发行镜像与单盘启动验收)、[T29 安装与拒绝证据](development/environment.md#267-t29-linux-live-安装与目标保护)、[T30 独立启动、中断与重装](development/environment.md#268-t30-安装失败与独立启动验收)、[T31 交接核对](development/environment.md#269-t31-内部交付材料与复验报告)、[T32 安装后 AT21 预验](development/environment.md#270-t32-安装后-at21-入口预验)、[T32 同候选自动复验](development/environment.md#271-t32-同候选自动复验) |
| [协作规则](governance/agent-collaboration.md) | 授权、工作区、执行、资源清理与交接 |
| [仓库治理](governance/repository-governance.md) | Git、PR、回流与 CI 原则；不代表远端配置已经生效 |
| [STANDARDS.md](STANDARDS.md) | 文档编写标准、元数据与 A/B/C 同步 |
| [许可与来源](governance/licensing-and-sources.md) | 原创许可边界、第三方和家族参考材料，含 [T29 Linux Live 来源与许可](governance/licensing-and-sources.md#t29-linux-live-来源与许可) |
| [ADR 0001](adr/0001-product-and-mvp-boundary.md) | 命名、纵向开发顺序及范围决定的理由与后果 |
| [ADR 0002](adr/0002-repository-foundation.md) | 通用治理提炼、兄弟项目参考与本项目适配决定 |
| [ADR 0003](adr/0003-diagnostic-export-candidate-a.md) | 候选 A 首项诊断导出的范围、契约与验收边界 |
| [ADR 0004](adr/0004-diagnostic-workbench-action-candidate-a2.md) | 候选 A A2 工作台可发现诊断导出动作、实现边界与验收矩阵 |
| [Ruleset 启用手册](../.github/rulesets/README.md) | 远端配置顺序、检查来源绑定、读回与失败恢复 |
| [安全报告](../SECURITY.md)、[行为规范](../CODE_OF_CONDUCT.md) | 私密漏洞报告与协作行为边界 |
| [2026 年 10 月开发日志](devlogs/2026-10.md) | 10 月完成内容、验证事实和交接记录 |
| [2026 年 11 月开发日志](devlogs/2026-11.md) | 工作台与电源实现、M1 内部预览、M2 文件工作流验收、M3 查询预检及日终提交回顾 |
| [2026 年 12 月开发日志](devlogs/2026-12.md) | [12 月 6 日工作台控件与复验](devlogs/2026-12.md#2026-12-06-日终提交回顾)、[12 月 11 日 M4 收口与提交回顾](devlogs/2026-12.md#2026-12-11-日终提交回顾)、[12 月 15 日 T28 发行镜像与单盘启动](devlogs/2026-12.md#2026-12-15-t28-发行镜像与单盘启动)、[T29 安装与目标保护](devlogs/2026-12.md#2026-12-15-t29-安装与目标保护)、[T30 安装失败与独立启动](devlogs/2026-12.md#2026-12-15-t30-安装失败与独立启动验收)、[T31 交接材料](devlogs/2026-12.md#2026-12-15-t31-内部交付材料与复验报告)、[T32 同候选自动复验](devlogs/2026-12.md#2026-12-15-t32-同候选自动复验)、[12 月 15 日提交回顾](devlogs/2026-12.md#2026-12-15-日终提交回顾) |

## 维护规则

- README 只保留稳定定位与入口；AGENTS / CLAUDE 只保留跨任务、跨阶段且启动即生效的约束，两份全文一致。
- 产品定义归产品规划，第一阶段大专题 / 子专题地图、可执行契约与任务状态归 MVP 规划；其他文档只引用编号和摘要，不另维护一套范围或任务表。
- “整体规划 → 大专题 → 子专题”可由文档内章节承载。阶段与能力分别组织，每项任务只有一个主要归属，跨主线关系作为协同；详细规则见[协作专题](governance/agent-collaboration.md#规划层级与状态来源)。
- current 建议控制在一页阅读量：当前能力、证据入口、下一步和临时停止线。历史流水下沉到月度 devlog；日期使用 Asia/Shanghai。
- 关键且长期的架构决定进入 ADR；普通实现细化直接更新已有专题，不为一次性讨论另建文档。
- 只有专题确实过大或出现独立维护责任时，才从 MVP 规划提取架构、UI 或运行说明，并同步所有链接。
- 正式目录建立后，聊天中的建议与早期导出都是历史上下文；聊天交付的完整 Markdown 副本必须标明来源和版本，不独立编辑。
- 文件名、目录名和稳定标识用英文；正文默认中文。代码、命令、路径、类型和外部项目名保留原文。

## 编号与版本

本次正式基线为文档 **2.0**。FR01–FR12 保留原需求含义；任务 T01–T32 与验收 AT01–AT24 在 2.0 中重新编排，引用时附基线版本，不能混用旧稿同号任务。文档版本、MVP 目标 `v0.1` 与未来发布标签分别管理。
