---
maintenance: normative
---

# 开发规范

沿用 Radish 系列的中文协作、明确类型、单维护者串行开发、单一正式来源与按风险验证。工程复杂度以真实问题为依据，不以文件、crate、测试或文档数量衡量完成度。

## 1. 日常推进与工程结构

先核对工作区，再读[当前状态](../status/current.md)和任务对应的[MVP 规划](../mvp-plan.md)。每轮优先完成可以复验的一条行为路径，交接写清启动入口、当前画面 / 能力、证据和下一项任务。

当前 Cargo workspace 包含 kernel、xtask 与复用共享视图的 host-runner；[kernel](../../kernel/src/lib.rs) 内以 services、shell、workbench 等模块承载边界；出现不同目标依赖、独立测试或稳定复用价值时再拆 crate，不为架构图机械建空目录。

共享核心以 no_std + alloc 为基线；宿主窗口库和 std 后端只在 host-runner / 测试工具中。UI 调用类型化服务，服务通过明确存储边界访问 FAT；文件语义不在不同入口重复实现。

## 2. 代码与资源

- 使用清楚的领域命名、早返回、浅调用层和结构化错误；优先标准库 / 核心库与现有能力，不预建万能 manager、factory、插件或事件总线。
- 沿用现有分层与配置入口，不用字符串标记、隐式全局状态或动态技巧替代明确类型；共享接口 / 格式变化同时复核生产者、消费者、示例、测试及版本 / 兼容语义。
- FileEntry、VolumeInfo、MemoryStats、OperationRecord 等具体类型承担真实职责；公共投影不反过来抹平类型。
- 单文件接近[分类体量上限](#单文件体量门禁)时评估职责；按同域职责拆分，不机械切片或增加无意义转发。
- 所有外部输入、地址与长度、整数运算、IO、超时、资源配额和格式边界显式验证。不能用空值或默认成功掩盖损坏。
- unsafe 局限于必要硬件 / 内存边界，注明安全前提、指针来源、物理 / 虚拟映射、对齐、别名、生命周期、并发与释放责任。
- 中断只采集事件；耗时服务在主循环按有界步骤推进。DMA 超时后先确认设备停止访问，不能按普通函数超时释放缓冲区。
- 日常可恢复错误返回 Result；panic 用于无法继续的内部错误并留下串口诊断，不跨 FFI 或回调边界失控展开。
- 新 fallback 必须有触发条件、可观察状态与停止线；不悄悄改写数据、降低持久化或隐藏原始失败。
- 时间用单调时钟表达阶段顺序；跨重启身份包含 boot_id，不能把时钟值当持久唯一 ID。

## 3. 依赖、工具链与版本

引入依赖前说明用途、替代方案、精确版本候选、no_std 特性、上游维护与许可；先实际验证再冻结。Git 依赖固定 commit，提交 Cargo.lock 和 rust-toolchain.toml；不得默认跟随主分支。更新 lockfile、联网下载和修改全局工具链按实际授权执行。

文档基线使用本文所属文档版本；MVP `v0.1` 表示产品能力目标。正式发行沿用家族日历版本 `vYY.M.RELEASE`，开发渠道可附 dev / test；[Cargo.toml](../../Cargo.toml) 的 workspace.package.version 是产品版本来源，打包器通过 CARGO_PKG_VERSION 写入清单。协议、磁盘格式、事件 schema 与产品版本分别管理；日历版本变化不替代兼容设计。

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

### 操作手册

| 任务 | 可执行入口 |
| --- | --- |
| 构建、内核、设备 | [本地检查与链接](runbooks/build-boot.md#t01-本地入口) · [镜像与虚拟机预算](runbooks/build-boot.md#t02-镜像与串口入口) |
| FAT、共享文件服务、正常电源 | [存储与服务](runbooks/storage-services.md) |
| 工作台、文件工作流与压力 | [交互复验](runbooks/workbench.md) |
| Shell、诊断导出、查询及故障 | [诊断与故障](runbooks/diagnostics.md) |
| 同盘循环、安装与交接 | [安装复验](runbooks/installation.md) · [内部候选交接](delivery.md) |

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

README 稳定定位；AGENTS 维护启动级规则，CLAUDE 仅作三行指针；产品 / MVP 专题维护正式契约；current 只记当前能力、阻塞、下一步；月度 devlog 保存过程；ADR 保存关键决定。具体职责见[文档导航](../README.md)。

提交遵循[仓库治理](../governance/repository-governance.md)，授权与清理遵循[协作规则](../governance/agent-collaboration.md)。交付写最终结果、实际证据、未验证项、风险和仓库状态；不把静态检查或宿主演示扩大成产品完成。

## 二进制资产门禁

本仓采用 [Radish 系列资产规则 v1](https://github.com/RadishIntelligence/.github/tree/main/asset-policy/v1)。单个二进制超过 5 MiB 时须登记例外，新增二进制合计超过 10 MiB 时提示复核。本仓的输出路径和例外以 [policy.tsv](../../.radish-assets/policy.tsv) 为准。

新克隆在仓库根目录运行 `git config --local core.hooksPath .githooks` 启用本地钩子。PR 检查会核对新增提交中的资产。可用 `bash .radish-assets/check.sh --staged` 检查暂存区。

## 单文件体量门禁

暂存区的四维体量由 `bash .radish-size/check.sh --staged` 检查。指标包括行数、UTF-8 字节、最长行与非空行平均字节。按类别读取[执行规则](../../.radish-size/check.sh)和[仓库基线](../../.radish-size/policy.tsv)。存量超标维度只许持平或缩小，禁止压成长行规避。

## 目录结构门禁

本仓采用 [Radish 系列目录结构规则 v1](https://github.com/RadishIntelligence/.github/tree/main/layout-policy/v1)。标准顶层目录统一小写，禁止在正式目录名中固化阶段/探针编号，禁止跟踪 `.DS_Store`、`.run/*.run.xml` 或嵌套未注册 `.git` 仓。规则脚本与仓库基线见[检查脚本](../../.radish-layout/check.sh)和[策略文件](../../.radish-layout/policy.tsv)，本地可用 `bash .radish-layout/check.sh --audit` 与 `--staged` 核验。
