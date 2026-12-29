---
maintenance: living
---

# 候选 A · 诊断导出

当时的候选、失败、未验范围和授权以原记录为准。历史“当前”“下一步”仅指记录时点，不能作为新批次授权。编号沿用[原环境清单](../../development/environment.md#历史章节索引)，跨章节按原编号检索。

[原件可达性](../evidence.md) · [记录索引](../README.md)

## 2026-12-20 来宾复核与工作流观察

### 2.77 候选 A A1 诊断导出主路径真实复核

2026-12-20（Asia/Shanghai），在当前工作区完成 A1 主路径真实复核。执行命令为：

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --shell-only --timeout-secs 600
```

运行目录为 `target/xtask-27867-1797755352398676000-0/`。该次固定 QEMU 11.1.2、x86_64、TCG、无网络，复用 T09 基础七例并新增 `t09-diagnostic` 第八例。A1 场景依次验证 `diagnose export report.json`、目标冲突、显式 `--overwrite`、关注操作导出和 `operations`，终端与共享 FileService 仍为同一入口。报告正文由 guest 写入后交给独立 FAT / JSON 工具读回，避免把超过串口单行预算的完整 JSON 通过 `cat` 重复编码进回复。报告文件最终由显式覆盖写回，因此 `report.json` 的导出操作 ID 为 `:4`，`focused.json` 的导出操作 ID 为 `:5`，校验器按最终文件状态核对。

**独立复核结果。** Docker 中的独立 FAT 工具对两份文件执行 `fsck.fat` 和原始读回，独立 JSON 解析器核对 schema、启动身份、操作记录、UTF-8 和关注操作。`report.json` 为 4839 字节，`focused.json` 为 6317 字节，两份文件均为有效 UTF-8 JSON，均未出现合成文件正文 `hidden-value`。FAT 检查返回 0，DATA 外区域保持不变，步骤记录为 `diagnostic_json=pass ... independent_json=true contents_excluded=true`。宿主最终记录 `T09 eight console cases complete; A1 diagnostic export and independent FAT / JSON verified`。

**范围与限制。** 本节只证明 A1 新建、冲突、显式覆盖、关注操作、快照不含文件正文、独立 FAT / JSON 和 DATA 外不变的主路径。QEMU 运行器在终端成功后按 shell-only 既有策略回收来宾，不能据此宣称 guest 正常关机。非法路径、只读、离线、资源上限、历史淘汰、写回失败矩阵和专用工作台按钮尚未在本节验证。该次也不是 T32 历史 77 次基础套件的重跑，不扩展为真实硬件、其他宿主、远端 CI、合并、推送、发布或部署结论。

### 2.78 候选 A A1 诊断导出失败矩阵真实复核

2026-12-20（Asia/Shanghai），在主路径复核后执行 A1 六类失败矩阵：

```sh
env RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --diagnostic-failures
```

最终成功运行目录为 `target/xtask-59783-1797765152295942000-0/`。固定 QEMU 11.1.2、x86_64、TCG、1 vCPU、512 MiB、`-nic none`，每个场景使用任务专用 DATA 副本。运行器对来宾串口协议、独立 FAT 工具、JSON 回复和副本前后摘要分别验收，六个场景均返回 `validation=pass`：

| 场景 | 来宾失败事实 | 独立盘面证据 |
| --- | --- | --- |
| 非法路径 | `InvalidPath` / `Validate`，没有 backend 写入 | 目录保持 seed 文件，`paths` 与 `fsck.fat -n` 均成功，未出现 `report.json` |
| 只读 | `ReadOnly` / `Validate`，没有 backend 写入 | 只读副本保持 seed 文件，FAT 检查成功，未出现 `report.json` |
| 离线 | `Corrupt` / `Mount`，卷状态为 `Offline` | `mdir` 与 `fsck.fat -n` 均非零，未把损坏卷当成可读成功 |
| 资源上限 | 快照在导出写入前返回 `ResourceLimit` | guest 预填 160 条非法操作且 `disk_writes=0`，单条导出命令失败，DATA 摘要不变 |
| 历史淘汰 | 快照在导出写入前返回 `ResourceLimit`，随后 `operations` 保留 256 条记录并报告淘汰 | guest 预填 257 条非法操作且 `disk_writes=0`，导出与查询均无磁盘写入，DATA 摘要不变 |
| 写回失败 | `Io` / `FileSync`，`created=true`、`written_bytes=980`、`persistence_confirmed=false` | `write-failure.json` 目录项保留部分写入，`report.json` 不存在，`fsck.fat -n` 非零；该损坏结果按失败事实记录，不伪报导出成功 |

资源上限和历史淘汰使用 guest 内预填的有限非法操作夹具，避免把串口逐条回放耗时误计为产品行为，同时仍由真实 `FileService` 记录、诊断快照和 FAT 工具复核。前五类拒绝场景的 DATA 副本摘要保持不变，写回失败只允许预期的部分写入变化；所有场景均核对 DATA 外区域未改变。矩阵证据只覆盖固定 QEMU / TCG、独立 FAT 与结构化 JSON 回复验证和任务专用虚拟盘，不扩展为真实硬件、其他宿主或发布结论。

宿主静态与回归门禁在本轮前后均通过：`python3 scripts/check-repo.py`、23 项脚本测试、`cargo +nightly-2026-10-13 xtask check`、63 项 xtask 宿主测试及 146 项 kernel 测试通过，1 项既有 AT06 测试按契约忽略。未执行推送、合并、远端 CI、发布或部署。

### 2.79 候选 A A1 受控工作流观察

在 §2.78 失败矩阵完成后，对 A1 的成功、只读、离线和写回失败路径做了受控工作流观察。观察范围是现有 Shell 命令注册表、工作台 `Intent::Command` 和已留存的固定 QEMU 串口 / FAT 证据，未启动新的图形人工验收，也未把代码审阅当作真人用户反馈。

- `diagnose` 已出现在共享帮助和命令查询中，终端和工作台终端均复用同一 Shell / FileService。当前使用者需要完整输入 `diagnose export <path>`，系统没有默认目标路径和工作台专用动作。
- 结构化 JSON 回复、操作 ID、阶段和部分副作用可沿用现有结果 / 详情查询。完整诊断 JSON 需要文件读回和独立工具检查，终端输出不承担报告浏览器职责。
- 失败路径保留真实错误和持久化边界，但没有把目标路径、覆盖意图或失败后的下一步恢复动作转成工作台引导。

这些是可发现性和恢复引导的受控观察项，不是用户满意度结论。A2 暂冻结为待确认的“工作台可发现诊断导出动作”候选，是否实现要等真实项目工作流反馈后决定。候选范围只复用现有 Shell / FileService，暂不加入第二套导出协议，也不扩展中文输入、回收站、版本或候选 B / C。

### 2.80 候选 A A2 工作台动作入口与前置拒绝复验

2026-12-20（Asia/Shanghai），在 A2 本地主机回归完成后执行固定 QEMU / TCG 工作台布局复验：

```sh
env RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-layout --timeout-secs 600
```

最终成功运行目录为 `target/xtask-17517-1797767955477529000-0/`。运行环境为 QEMU 11.1.2、x86_64、TCG、1 vCPU、512 MiB、`-nic none`，DATA 盘按本项只读边界检查。AT07 通过 Tab 到达 `DiagnosticExport`，打开路径对话框，输入 `../outside.json` 后在服务操作前得到 `InputInvalid`，随后退出对话框并回到双面板布局。步骤记录为 `at07_workbench=pass keyboard_pointer=verified host_pixels=exact independent_pixels=pass disk_sha256=unchanged`。

本节只证明工作台动作可发现、路径对话框可达和卷外路径在服务前拒绝。运行器在既定终点停止来宾，不能据此宣称正常关机或 A2 可写导出。A2 可写来宾导出成功、冲突、取消、显式覆盖，结构化回复核对以及独立 FAT / JSON 读回和 DATA 外边界核对仍待下一轮完成。

## A2 类型化请求宿主复验

2026-12-27（Asia/Shanghai），macOS arm64，基线 `79697405dce37b8dda02e017fe7f30a4125be41a` 加工作树差异。五次运行的 `007.stdout` 均指向该提交，`008.stdout` 分别有 36、36、36、47、47 行，均含 14 个 Rust 文件。过程中另有文档和检查器修改。下表按运行顺序记录，目录均位于 `target/`。本批为开发验证。

在仓库根使用 `env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask` 加下表参数，五个入口均退出 0。

| 参数 | 运行目录 | 结果 |
| --- | --- | --- |
| `check` | `xtask-35345-1798377896090429000-0` | 格式、宿主与内核检查通过 |
| `test --host` | `xtask-41374-1798377925178666000-0` | xtask 65 通过，host-runner 0 项，kernel 152 通过，1 项专用输入测试留至下行 |
| `test --host --shell-equivalence` | `xtask-35344-1798377946657757000-0` | AT06 宿主专用用例通过，8 条回复、2 个容量事件 |
| `build --profile dev --fresh` | `xtask-53219-1798378214768346000-0` | dev 静态 ELF 链接与校验通过 |
| `build --profile release --fresh` | `xtask-53218-1798378221401716000-0` | release 静态 ELF 链接与校验通过 |

复核时按本批 14 条 Rust 相对路径的 C 顺序逐件执行 `shasum -a 256`，对含路径的输出再取 SHA-256 为 `a252dd6613b384709b55a54fa6023f7bdffa3d31aa938668cec0dd65c54abfd4`。此摘要采于本轮检查后。dev / release ELF 的 SHA-256 分别为 `70ab0c6b47dda68ea1e0fcb957c0c9a0858bfb1d0d505a14f50340c0f2c94bfc` 和 `e10308f882fd50d9f762a2aeda52d1e629071c12782a216d33992c96d7c96571`。

[六项工作台用例](../../../kernel/src/workbench/tests/diagnostic.rs)覆盖目标预览、创建、同路径冲突、取消保留原字节、覆盖产生新身份、终端冲突隔离、非法路径与输入重置、只读、离线、FileSync 失败和快照超限。宿主像素比较覆盖 320×240、1024×768。极窄窗口对超长路径仍省略左部，非 ASCII 沿用受限字形。没有取得新路径的真实来宾、独立 FAT / JSON 读回或真人试用证据。

额外运行 `cargo +nightly-2026-10-13 clippy -p radishroot-kernel --locked --offline --target aarch64-apple-darwin --lib --tests -- -D warnings`，退出 101。测试目标有三处既有告警，分别为 `kernel/src/services/tests.rs:1316`、`kernel/src/storage/fat.rs:146` 和 `kernel/src/surface/tests.rs:28`，均在本批未改动文件。

## A2 专项工具与宿主验证

2026-12-29（Asia/Shanghai），macOS arm64。开发基线 `9ea3917ed374e5fcb979d6d0f15ee3592c5ce579` 加工作树差异。下列四次运行的 `007.stdout` 均指向该提交，`008.stdout` 均为 9 行，包含按目录折叠的未跟踪文件。展开后共 11 个 Rust 文件和 `tools/boot/check-fat.sh`。按仓库相对路径的 C 顺序逐件执行 `shasum -a 256`，对含路径的输出再取 SHA-256 为 `08052250028ba56175f819699b81bd152f66fac66d042e4ff87ee704555dd461`。文档另行同步。

仓库根执行 `env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask` 加下表参数，四项均退出 0。目录位于 `target/`。

| 参数 | 运行目录 | 结果 |
| --- | --- | --- |
| `test --host --workbench-diagnostic-export` | `xtask-33228-1798544908561673000-0` | 16 个检查点、4 组标题和路径字形、9 条命令回复、9 条服务记录、7 个回复反例均符合预期 |
| `check` | `xtask-33620-1798544913458833000-0` | 格式、宿主、内核检查通过 |
| `test --host` | `xtask-34589-1798544929223697000-0` | xtask 71 通过，host-runner 0 项，kernel 153 通过，1 项专用输入测试另行执行 |
| `test --host --shell-equivalence` | `xtask-35388-1798544944187151000-0` | AT06 宿主 8 条回复、2 个容量事件通过 |

[输入序列](../../../kernel/src/workbench/tests/diagnostic/scenario.rs)在内存 FAT 和工作台上执行，详情见专项目录的 `a2-host.log` 和 `steps.txt`。固定宿主启动 ID 为 `01010101010101010101010101010101`。初始探测与加载占用 1、2，成功后刷新为 4、8。越卷拒绝和取消均无额外提交。操作 5、6、9 报同名冲突，写入量均为零。取消后 `keep.json` 原字节保持，终端冲突未弹出文件区确认框。三次 `explain` 分别与 `operations` 内的 3、5、7 对齐。

| 导出 | 专项目录内报告 | 字节 | SHA-256 |
| --- | --- | ---: | --- |
| 创建 3 | `a2-host-created.json` | 2594 | `0879a9784c0dd2e695ea77982a5d2488b0e69391092a088e80ec6ec6c49ec76d` |
| 覆盖 7 | `a2-host-replaced.json` | 7017 | `fe14d9353277a415e193fd158bb8ca701440912b3903afab5cebf9e07f35f763` |

报告与写入操作的身份、卷、长度和采样前历史一致。篡改操作 ID、冲突写入量、目标、错误码、持久化标志、详情记录或事件均被拒绝。合成反例另覆盖未完成帧、非法 JSON、错配运行环境、文件列表和 FAT 检查结果。开发中新增帧测试曾因临时借用导致检查失败（`xtask-32642-1798544879138613000-0`），明确闭包参数类型后重跑上表各项。额外的 xtask 全目标 Clippy（`-D warnings`）与 `sh -n tools/boot/check-fat.sh` 通过。

本轮未启动 QEMU、容器或 GUI，未制作虚拟盘。未验证实际键鼠与屏幕、正常关机、独立 FAT / JSON、DATA 外区域及故障场景的来宾表现。[专项操作手册](../../development/runbooks/diagnostics.md#a2-工作台导出专项)和[验收矩阵](../../planning/candidate-a.md#验收矩阵)分别列出入口与其余证据要求。

## A2 可写来宾与独立读盘

2026-12-29（Asia/Shanghai），macOS arm64。在[专项宿主验证](#a2-专项工具与宿主验证)的同一份代码上执行一次[可写主路径](../../development/runbooks/diagnostics.md#a2-工作台导出专项)，退出 0，无重试。仓库根命令如下。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --vm --workbench-diagnostic-export
```

原件根目录为 `target/xtask-39403-1798545289114298000-0/`。以下路径相对此目录。运行记录 `007.stdout` 指向 `9ea3917ed374e5fcb979d6d0f15ee3592c5ce579`，`008.stdout` 有 16 行，展开后为 12 个代码与脚本文件、7 个文档文件。代码与脚本按上节方法复算的 SHA-256 仍为 `08052250028ba56175f819699b81bd152f66fac66d042e4ff87ee704555dd461`。本次验收后、回写文档前将全部 19 个差异文件的摘要留在 `review-worktree.sha256`，该清单的 SHA-256 为 `d86c8cd50b00cf3e5f8771e6cbc3be7f6d8b3e2456f3ed072d7850169f352b59`。

### 来宾与交互

普通 release 内核，QEMU 11.1.2、x86_64、TCG、pc-q35-11.1、1 vCPU、512 MiB、1024×768，无窗口、无网络。引导源盘只读，DATA 副本可写，各 1 GiB。启动 ID 为 `13e27e3c05f594042de7d5b798df79ae`。工作台日志与画面保留在 `boot-39403-1798545314554383000-6/`。

- 初始帧和 16 个检查点均通过独立像素检查，损坏像素反例均被拒绝。四组标题和规范化目标字形通过。可写场景未做宿主全屏逐像素重放。
- Tab / Enter 打开 Export。越卷输入得到 `InputInvalid`，Esc 返回文件区。指针提交相对路径 `new report.json`。两次绝对路径冲突均默认选中取消。点击背景仍在对话框内，回车取消第一次，第二次按 Tab 再回车显式覆盖。终端冲突未弹出文件区确认。
- 9 条场景回复与 9 条服务记录对照。初始探测、加载和刷新为 1、2、4、8。创建 3、覆盖 7 均报告持久化确认。冲突 5、6、9 均为 `AlreadyExists`，写入 0 字节。前置拒绝和取消没有额外服务请求。`operations` 与三次 `explain` 对齐 3、5、7 的记录与终态。
- 第 10 条回复对应关机操作 10。串口依次记录同步确认、设备停止（复位确认、总线主控关闭、分配与共享计数归零）和平台关机请求。QMP 记录 `guest=true`、`reason=guest-shutdown`。PID 40687 自然退出，退出码 0，耗时 15096 ms，无超时或宿主终止。

### 关机后核对

启动前分别制盘、预置和预检。来宾退出后第 4 个离线容器只读复核 DATA，使用 mtools 4.0.48-1 与 dosfstools 4.2-1.2。四个容器均使用[锁定镜像](../../../tools/boot/manifest.tsv)，每次 1 CPU、256 MiB。预检和退出后原件分别在 `fat-tools-39403-1798545311788380000-5/output/` 与 `fat-tools-39403-1798545334125575000-9/output/`。

| 文件 | 字节 | 核对结果 | 读回文件 SHA-256 |
| --- | ---: | --- | --- |
| `keep.json` | 28 | `keep.bin` 与预检原字节一致 | `95a45dfbbff5962d8c1281f76a88f3644e258c612dceb482160d9dcc74b8b446` |
| `new report.json` | 2795 | `diagnostic-created.json` 对应操作 3，采样代次 0，含前 2 条操作、12 个事件 | `6e3bba9f666ce3be2b44dfffcfd4c00ea7f4c382b39f558036da525a66d11d01` |
| `replace.json` | 7218 | `diagnostic-replaced.json` 对应操作 7，采样代次 1，含前 6 条操作、38 个事件 | `73e9198cd108f35a0ec6cb65adf83fefb8728489575ace3d64390a47d42a275d` |

`mdir` 仅列出上表三条路径。`fsck.fat -n` 返回 0，摘要计 4 项，另查 FAT 根目录确认含 `DATA` 卷标和三个普通文件。两份 UTF-8 JSON 的启动、卷、操作身份、长度和采样前历史与命令及服务记录一致。另以 Python 标准库核对重复键、17 张 PPM 摘要、独立提取的 938458624 字节 DATA 与整盘对应区间。两次整盘核对确认源盘未变，副本仅 DATA 内变化。

| 运行原件 | SHA-256 |
| --- | --- |
| `image-39403-1798545297391719000-2/inputs/kernel.elf` | `e10308f882fd50d9f762a2aeda52d1e629071c12782a216d33992c96d7c96571` |
| `image-39403-1798545297391719000-2/output/disk.raw` | `9fc13e6b10223cc70e74a0c51f371cd91bc5cdd20a556a564271bb0613621d9f` |
| `data-39403-1798545309463796000-3/disk.raw` 预置后 | `67fd7869a7f335c0ad28914bce4465dab5ed7a69b16f4e86f6400dfeaa959628` |
| 同一副本关机后 | `1bbf9a9cb10a46756a33acf91b822bf7c5d4305dbac061b881ceebbebb6bbfcd` |
| `steps.txt` | `1b4c902d34f0e55142a63dcd7c2e5054804a9254aef0e8b0e61c72edda569794` |

已复核来宾进程、4 个容器和两处私有套接字目录均已回收，保留虚拟盘与运行原件。此次未验指针点取消、空值、根路径、非法名称、关注操作、故障展示与恢复、人工体验或安装。[A2 验收矩阵](../../planning/candidate-a.md#验收矩阵)保留分项边界。

## A2 失败展示与恢复宿主复验

2026-12-29（Asia/Shanghai），macOS arm64，P1 开发基线为 `93bf9d06bc47782078c5c2c154255eed8de42764` 加 7 个 Rust 文件的工作树差异。下表各次运行的 `007.stdout` 和 `008.stdout` 一致。按仓库相对路径的 C 顺序逐件执行 `shasum -a 256`，对含路径的输出再取 SHA-256 为 `e67253c484bcd087901fc9675c0b8ac7c11b361d7605cc995badc780b15fae87`。文档随后同步。

### 失败复现与修正

在内存 FAT 上执行[文件区回归](../../../kernel/src/workbench/tests/diagnostic/failure.rs)。修复前，320×240 的详情区仅能显示 3 行，向下翻页的起始行从 0 跳到 5，跨过目标和已接受字节。只读导出操作 2 的详情指向列表操作 1。FileSync 失败后再导出，离线拒绝操作 4 的详情仍指向首次失败 2。以上编号只对应各自的宿主夹具。

- 修复后在 320×240 与 1024×768 逐页核对 FileSync 详情并向上返回。服务报告创建已发生、已接受字节大于零、最后完成 Write、失败于 FileSync，目标状态及持久化均未知。移开指针后比对状态、最后完成阶段、目标、字节和持久化文字的宿主前景像素。关闭详情后用 `explain` 查询到同一记录，查询没有分配新服务操作。
- 只读和后续离线拒绝均打开本次失败。另用 GPT 布局不可用的夹具验证文件区明确标出启动详情并保留 Mount 首错，终端仍可查看后续导出在 Validate 的拒绝。
- 过期详情显示记录已淘汰，关闭后保留原结果身份。[工作台导出用例](../../../kernel/src/workbench/tests/diagnostic.rs)在同一组超限历史上分别验证已淘汰、从未分配和仍可查的关注 ID。前两项在查找阶段拒绝，最后一项在采样阶段返回 ResourceLimit。三项均无写入操作 ID。终端异启动关注拒绝与有效关注成功另验，文件区导出不携带关注 ID。

### 运行原件

仓库根执行 `env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask` 加下表参数，均退出 0。运行目录位于 `target/`。

| 参数 | 运行目录 | 结果 |
| --- | --- | --- |
| `check` | `xtask-59759-1798546436477430000-0` | 格式、宿主与内核检查通过 |
| `test --host` | `xtask-60662-1798546450614902000-0` | xtask 71 通过，host-runner 0 项，kernel 159 通过，含工作台诊断导出 13 项。另 1 项由 AT06 专用入口执行 |
| `test --host --workbench-diagnostic-export` | `xtask-61560-1798546464394207000-0` | 主路径 9 条回复、4 组标题与目标字形、7 个反例符合预期 |
| `test --host --shell-equivalence` | `xtask-61921-1798546469048491000-0` | AT06 宿主 8 条回复、2 个容量事件通过 |
| `build --profile release --fresh` | `xtask-62251-1798546473639479000-0` | 静态 ELF 链接与校验通过，SHA-256 为 `85b97fb150552def48077fdbe7ed1489f9c7405fd9d90b4115ab27f36ea04a8b` |

额外对内核宿主测试目标执行 Clippy，退出 0，仍有[此前记录](#a2-类型化请求宿主复验)中的三处既有告警。本批未启动 QEMU、容器或 GUI。前一批可写来宾验证早于本次实现变更，不能据此认定修复后的来宾界面、故障盘残留、正常关机或人工体验已通过。
