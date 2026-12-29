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

2026-12-29 日终从上述来宾目录补录以下 SHA-256，供后续比对。

| 可写来宾原件 | 日终摘要 |
| --- | --- |
| `serial.log` | `feab8792c5e7cf67ddbf423d9b226e211fe7c0e432a340bb2b5a59e63956d439` |
| `qmp.jsonl` | `11d1031d1f465274710b6f1e5397e24ed2acd5d4aabf00c8967aaf3de15fbd34` |
| `workbench-screen-report.json` | `dbebe4b9266e7484bb2783fea0c70dd6e61676d6bed23c417b36dff9a335a6b3` |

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

## A2 FileSync 专项工具与宿主验证

2026-12-29（Asia/Shanghai），macOS arm64，基线 `a0213c01f5098b77dcf6084a683f6423b6c203d0` 加 12 个 Rust 文件和 `tools/boot/check-fat.sh` 的工作树差异。下表 6 次运行的 `007.stdout`、`008.stdout` 分别一致。对含新增文件的 13 个相对路径按 C 顺序执行 `shasum -a 256`，再对含路径的输出取 SHA-256，结果为 `9df2290fd8b0694b3f19db4c95c2414c5331dd48325f2c9e14e42857ac0f7e97`。文档随后同步。

### 文件区到终端的宿主观察

按[故障手册](../../development/runbooks/diagnostics.md#a2-filesync-故障专项)运行[内存 FAT 工作台](../../../kernel/src/workbench/tests/diagnostic/file_sync.rs)。本次固定启动 ID 为 `01010101010101010101010101010101`。以下编号仅属于这个夹具。终端 7 条回复和文件区 2 次详情共占 9 个命令号，服务操作 6 条，无淘汰。

| 操作号 | 输入或来源 | 观察结果 |
| --- | --- | --- |
| 1、2 | 启动探测和工作台加载 | 列表成功，仅有预置文件 |
| 3 | Export 提交 `failed.json` | `Io / FileSync`，原因含 `InjectedWrite`，最后完成 Write。创建步骤已完成，已接受 2594 字节，目标状态和持久化未知 |
| 4 | 操作 3 引起的刷新 | `Offline / Validate`，目录代次 1，刷新失败仍指向操作 3 |
| 5 | Export 提交 `/data/offline.json` | `Offline / Validate`，无写入。第二次详情指向 5，未沿用 3 |
| 6 | 关闭详情后执行 `shutdown` | `Offline / Validate`，无写入。工作台仍可查询，卷的失败操作仍为 3 |

首次详情与关闭后的 `explain`、关机被拒后的 `explain` 在记录和事件上相同。`operations` 按编号还原两次导出、刷新和关机，`volumes` 保留首错。1024×768 共检查 13 个状态，在 6 个画面上按锁定 10×20 字体核对 15 行、299 个字格，含动态字节数。[回复检查](../../../xtask/src/vm_workbench/diagnostic_failure/trace.rs)拒绝 11 份篡改副本，含所有副本一致谎报持久化确认的反例。

### 工具复验与边界

使用本仓离线缓存，前缀为 `env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask`。目录均相对 `target/`。

| 参数 | 原件目录 | 本次结果 |
| --- | --- | --- |
| `test --host --workbench-diagnostic-failure` | `xtask-88092-1798547557590301000-0` | 通过上述场景和反例 |
| `check` | `xtask-88524-1798547562376755000-0` | 格式、宿主与内核检查通过 |
| `test --host` | `xtask-89423-1798547577002108000-0` | xtask 79 项、kernel 160 项通过，host-runner 0 项。另 1 项由 AT06 入口执行 |
| `test --host --workbench-diagnostic-export` | `xtask-91694-1798547592339240000-0` | 原主路径 9 条回复、4 组标题与目标字形、7 份反例通过 |
| `test --host --shell-equivalence` | `xtask-92056-1798547598069903000-0` | AT06 宿主 8 条回复、2 个容量事件通过 |
| `build --profile release --fresh` | `xtask-92395-1798547602996662000-0` | 静态 ELF 校验通过，SHA-256 为 `85b97fb150552def48077fdbe7ed1489f9c7405fd9d90b4115ab27f36ea04a8b` |

首行原件 `a2-filesync-host.log` 的 SHA-256 为 `2ada1f41516c07adb915d0d5cd1657359aaa0edecd108cc1c3c8c48ab5db3741`，`steps.txt` 为 `16299e025818c54344c54dee808b9bc5416bc74c0893d95242d5db01dd4c81ff`。

另以 `--locked --offline --release --target x86_64-unknown-none -p radishroot-kernel --features boot-test --bin radishroot-kernel` 在临时目录完成静态构建，ELF 的 SHA-256 为 `fabdf72488edb0117433b33637fe415ab553de157aca10ecf3fbd8ae7fe75a5b`。内核宿主测试目标的补充 Clippy 退出 0，仍有[此前三条告警](#a2-类型化请求宿主复验)。

[来宾入口](../../../xtask/src/vm_workbench/diagnostic_failure.rs)的启动与拒绝信号、帧、详情顺序及[残留判据](../../../xtask/src/vm_workbench/diagnostic_failure/disk.rs)使用合成输入做了宿主单测。`sh -n tools/boot/check-fat.sh` 仅检查语法。本批未启动 QEMU、容器或 GUI，未制盘或读盘。已接受字节数不代表盘面长度。来宾键鼠与像素、宿主回收、零长残留、无关文件、只读 fsck 和盘摘要仍待实测。

## A2 FileSync 来宾与故障残留

2026-12-29（Asia/Shanghai），macOS arm64。按[专项手册](../../development/runbooks/diagnostics.md#a2-filesync-故障专项)执行下列命令一次，退出 0，无重试。首次导出和后续离线拒绝均符合预期。本次通过的是失败路径验收，导出未成功，来宾未自然关机。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --vm --workbench-diagnostic-failure
```

原件根目录为 `target/xtask-1340-1798548185532980000-0/`。以下路径相对此处。`007.stdout` 指向 `a0213c01f5098b77dcf6084a683f6423b6c203d0`，`008.stdout` 记 17 行，展开后为 13 个源码与脚本文件、7 个文档文件。启动前留存清单，退出后、回写文档前逐件核对一致。源码与脚本摘要为 `9df2290fd8b0694b3f19db4c95c2414c5331dd48325f2c9e14e42857ac0f7e97`，与[本次宿主验证](#a2-filesync-专项工具与宿主验证)相同，注入版内核 ELF 摘要也相同。

### 工作台与退出

`boot-test` release 内核，模式 `t10-file-sync`，QEMU 11.1.2、x86_64、TCG、pc-q35-11.1、1 vCPU、512 MiB、1024×768，无窗口、无网络。只读引导源盘及可写 DATA 副本各 1 GiB。启动 ID 为 `dff005c0f18462a6581a8d3655b722da`，原件在 `boot-1340-1798548207516066000-6/`。

| 操作 | 观察 | 对照 `serial.log` 行号 |
| --- | --- | --- |
| 1、2 | 启动探测和初始目录加载成功，仅见 `keep.json`。适配层一次性 FileSync 注入 | 59、60、79、80 |
| 3、4 | 文件区 Export 提交 `failed.json`，创建已发生，最后完成 Write，`Io / FileSync`，已接受 2795 字节，目标及持久化未知。刷新 4 归属 3，因离线失败 | 153、157、177、424 |
| 5 | 第二个目标 `/data/offline.json` 在 `Validate` 被 `Offline` 拒绝，未写入。打开详情指向 5 | 539、561 |
| 6 及后续查询 | 关闭详情后 `shutdown` 同样被离线拒绝，未发出平台关机请求。`volumes` 首错仍为 3，`operations` 共 6 条。操作 3 的最初详情和两次 `explain` 输出一致 | 628、886、944、1173 |

串口共 7 条命令回复、2 条文件区详情。13 张 PPM 的帧、文件摘要和 QMP 截图记录一致，独立像素检查及损坏像素反例通过。两组目标、失败提示及详情按本次字节数逐格核对。未作宿主全屏重放。末帧代次 435，`power=running`，无待处理动作和输入重置。

`steps.txt` 记录 1 次 VM 启动、1 张源盘、1 张副本。最后查询完成后由宿主停止并等待 PID 2606 退出，信号 9，用时 13093 ms，无超时。随后才执行退出后的读盘容器。已复核该 PID、QMP 与串口私有套接字目录和 4 个命名容器均不存在。保留本次任务盘与验收原件，未执行修复或重新挂载。

### 目录项、未引用簇与写回状态

[锁定镜像](../../../tools/boot/manifest.tsv)在本地串行运行 4 次，各 1 CPU、256 MiB，禁联网与拉取。依次制盘、预置、预检、退出后只读核对。后两次读盘原件分别在 `fat-tools-1340-1798548205074575000-5/output/` 和 `fat-tools-1340-1798548225498707000-9/output/`，使用 mtools 4.0.48-1 与 dosfstools 4.2-1.2。

- 预检仅有 `keep.json`，`fsck.fat -n` 返回 0。退出后 `mdir` 和两次 `mcopy` 均返回 0。`keep.json` 的 25 字节未变，`failed.json` 目录项起始簇和长度均为 0，读回为空。未发现 `offline.json`。
- 退出后 `fsck.fat -n` 返回 1，报告引导扇区与备份在偏移 65 处为 01/00、脏标记、1 个未引用簇（4096 字节），明确未修改文件系统。根目录另有 DATA 卷标。整盘复算确认源盘未变，副本在 DATA 外与源盘一致，独立提取的 938458624 字节 DATA 与盘内区间逐字节相同。
- **补充只读复核。** 以 Python 标准库检查两份 FAT 分配表和目录项。簇 4 在预检时未分配且全零，退出后已分配，无目录项或上游簇引用。在退出后的 `data.fat` 偏移 1859584 读取前 2795 字节，可解析为无重复键的 UTF-8 `radishroot.diagnostic` v1，余下字节为零。启动 ID 和导出操作 3 匹配，载荷为导出前的代次 0 快照，卷为 ready，含前 2 条列表操作和 12 个事件。此处为本次离线观察，不把固定簇号或字节数作为通用判据。

目录可见长度为零仍可能留有报告内容。未引用簇中的字节不能证明文件写回成功，也不能恢复出包含本次失败的事后报告。来宾的持久化结论保持未知。真实只读卷、启动首错、超限、淘汰、小屏、人工使用与安装未在本次验证。

### FileSync 原件摘要

| 原件或区间 | SHA-256 |
| --- | --- |
| `review-worktree.sha256` | `6fcbf43c8a23f343a5d88c79ea455a43fe3b774304c05a042f025bc3105fb109` |
| `image-1340-1798548194138649000-2/inputs/kernel.elf` | `fabdf72488edb0117433b33637fe415ab553de157aca10ecf3fbd8ae7fe75a5b` |
| `image-1340-1798548194138649000-2/output/disk.raw` | `78c2a4870b21c8ecc962489cede4474fc01b6abff6d445df024eb2ec5840ab85` |
| `data-1340-1798548202805600000-3/disk.raw` 预置后 | `b3cb416e8c45f7e4dcb88baa8725f1656e97bdf0afdb5c06994b6a8cbe9acf44` |
| 同一副本退出后 | `2f901aa16b45703aabad1b155b6569911a3b85a98103a022459a979aab9ffda0` |
| 退出后 `data.fat` | `9187d530202261a687d4ebddb5201734fd75dedcee0881af1ff8bf9d26c9b8b3` |
| 未引用簇内 2795 字节 | `b5154701b2824d0af9c1342b30fe35d965ba5a8725ebb94317e888fcbe2b8dc5` |
| `serial.log` | `f888f55544d345ef19fe15502ccecae71be292a973fb6b972563e89eb00068c7` |
| `qmp.jsonl` | `8509f2f5a83f6716e83c2deb228841afecef46f0d88fad66986764d7818f45ff` |
| `workbench-screen-report.json` | `ee5e5db1609015be1e657decc78d6187af9882b344cb1754c479f6fb7054d8ec` |
| `steps.txt` | `f1bfab0506d51f4d0d2735dbbd77be48c30e66951bf3297684a0e588c9a053e2` |
| 补充复核输出 `review-offline.txt` | `b7475c2e51cfbdfc33ad35964dba7c40bc7b421a343a582c635136322e423d4e` |

## A2 只读卷与输入边界专项宿主验证

2026-12-29（Asia/Shanghai），macOS arm64。基线 `bd91d995472f39fa92ed86c0f3ca818801f4af7b` 加工作树差异。下表 7 个运行目录的 `007.stdout`、`008.stdout` 分别一致。FileSync 字形校验从 `diagnostic_failure/pixels.rs` 迁入[拒绝场景共用模块](../../../xtask/src/vm_workbench/diagnostic_rejection/pixels.rs)。对改动后仍存在的 19 个 Rust 文件（含新增）按仓库相对路径 C 顺序执行 `shasum -a 256`，首行目录内 `review-source.sha256` 的 SHA-256 为 `de7ffdcc4a256c51de185d424a31235b9677ac3579cc86672a9de9afaaed54f5`。文档随后同步。

### 只读工作台的宿主观察

按[操作手册](../../development/runbooks/diagnostics.md#a2-只读卷与输入边界专项)执行[宿主场景](../../../kernel/src/workbench/tests/diagnostic/readonly.rs)。内存 FAT 预置 `keep.json` 后，块设备只读，收到任何块写请求都会使测试失败。启动 ID 固定为 `01010101010101010101010101010101`。下列编号只对应此夹具。

| 操作 | 观察 |
| --- | --- |
| 启动探测与工作台初始列表 | 操作 1、2 成功，卷为只读且 ready，目录 1 项，代次 0 |
| 在 Export 依次确认空串、两个空格、`/data`、`.`、`bad:name`、`../outside`、`a//b` | 7 次均为 `InputInvalid`，对话框和草稿保留，焦点仍在输入框，逐次用 Esc 退出 |
| 预览 `/data/keep.json` 后用指针点击 Cancel | 返回文件区，草稿清空。至此命令历史、结果和待处理动作均为空，下一服务号仍为 3 |
| 用指针提交相对路径 `readonly.json` | 命令 1、操作 3，目标 `/data/readonly.json`。在 Validate 被 ReadOnly 拒绝，无已完成阶段，无创建、无写入、未确认持久化 |
| 打开详情，关闭后按实际 ID 查询 | 详情为命令 2，`explain` 为命令 3，两者记录和事件 13–15 相同。命令 4 核对卷仍只读、ready 且未登记卷故障。命令 5 仅查到两次列表和一次拒绝，未多出刷新 |
| 请求关机 | 命令 6、操作 4 返回 `power-prepared`，`power_completed=false`。仅验证宿主准备结果 |

1024×768 下核对 18 个状态。在其中 13 个画面核对 903 个字格，含只读卷标识、拒绝提示、目标与失败详情。另从锁定的 10×20 BDF 独立计算 95 个可打印 ASCII 字形摘要，复核宿主输出。7 种输入显示同一条“需要诊断目标路径”的英文提示，未具体区分非法名称与越卷。记录当前可见行为，未更改提示。

[回复判据](../../../xtask/src/vm_workbench/diagnostic_readonly/trace.rs)拒绝 12 份篡改副本，包括占用命令编号、详情指向列表操作、虚构写入、错误卷状态和提前宣称关机完成。来宾输入、启动标记、状态帧、文件清单与整盘摘要的反例仅用合成材料做宿主单测。

### 本次离线验证

命令前缀为 `env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask`。目录相对 `target/`。

| 参数 | 原件目录 | 结果 |
| --- | --- | --- |
| `test --host --workbench-diagnostic-readonly` | `xtask-22965-1798549099532320000-0` | 5 条命令回复、1 条详情及上述状态、字形、反例通过 |
| `check` | `xtask-23330-1798549104531100000-0` | 格式、宿主与内核检查通过 |
| `test --host` | `xtask-24240-1798549119756483000-0` | xtask 86 项、kernel 161 项通过，含工作台诊断 15 项。host-runner 0 项，另 1 项由 AT06 入口执行 |
| `test --host --workbench-diagnostic-failure` | `xtask-25156-1798549135119766000-0` | 13 个状态、299 个字格、11 份反例通过。去掉新增的帧字段 `notice` 后，29 行 `FS:` 记录与上轮宿主原件一致 |
| `test --host --workbench-diagnostic-export` | `xtask-25573-1798549140031943000-0` | 导出主路径 9 条回复、4 组标题及目标字形、7 份反例通过 |
| `test --host --shell-equivalence` | `xtask-26046-1798549144876102000-0` | AT06 宿主 8 条回复、2 个容量事件通过 |
| `build --profile release --fresh` | `xtask-26493-1798549149726059000-0` | 静态 ELF 校验通过，SHA-256 为 `85b97fb150552def48077fdbe7ed1489f9c7405fd9d90b4115ab27f36ea04a8b` |

首行目录内 `a2-readonly-host.log` 的 SHA-256 为 `c33c8dddcea13bdb24cd914c4c333eb12fc06b2583c22ec1e882a974bc14c2a0`，`steps.txt` 为 `b1c5642273aed796733c848695a4abd6515f6e3ae16670c65272d4d713118d59`。xtask 全目标 Clippy 按警告即错误通过。额外检查内核宿主测试目标时仍有[三处既有告警](#a2-类型化请求宿主复验)。

本批未运行 QEMU、容器或 GUI，未制盘、读盘。真实键鼠输入、截图、同盘全屏重放、自然关机、整盘不变和独立 FAT 复核待验。此前 AT07、可写主路径与 FileSync 故障来宾各自保留原验证范围。

## A2 只读卷来宾与输入边界复核

2026-12-29（Asia/Shanghai），macOS arm64。按[操作手册](../../development/runbooks/diagnostics.md#a2-只读卷与输入边界专项)执行一次，退出 0，无重试。下述输入拒绝、指针取消、只读导出拒绝和自然关机均符合预期。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --vm --workbench-diagnostic-readonly
```

原件根目录为 `target/xtask-33093-1798549401870691000-0/`，以下路径相对此处。`007.stdout` 指向 `bd91d995472f39fa92ed86c0f3ca818801f4af7b`。`008.stdout` 记录工作树差异，含字形模块迁移。启动前留存仍存在的 19 个 Rust 文件和 7 个文档文件清单，退出后、回写文档前逐件复核，并确认旧路径已移除。Rust 文件清单的 SHA-256 为 `de7ffdcc4a256c51de185d424a31235b9677ac3579cc86672a9de9afaaed54f5`，与[宿主验证](#a2-只读卷与输入边界专项宿主验证)一致，普通 release 内核 ELF 也与该轮一致。

### 只读输入与操作归属

QEMU 11.1.2、x86_64、TCG、pc-q35-11.1、1 vCPU、512 MiB、1024×768，无窗口、无网络、无故障注入。启动 ID 为 `de4b1d8ed8762d59fef031638f48d86b`。串口、QMP、截图、消费步骤与宿主重放保留在 `boot-33093-1798549421292706000-5/`。

| 交互 | 来宾观察 | `serial.log` 行号 |
| --- | --- | --- |
| 启动与目录加载 | DATA 设备只读，操作 1、2 是两次列表，初始目录仅有 `keep.json`，代次 0 | 53、59、77–78 |
| 七次输入拒绝 | 逐字符还原空串、两个空格、`/data`、`.`、`bad:name`、`../outside`、`a//b`。每次 `InputInvalid`，焦点在编辑框，结果数 0，按 Esc 退出 | 91–326 |
| 指针取消 | 预览 `/data/keep.json` 后点击 Cancel，返回文件区。至此无命令回复，未新增服务操作 | 337–422 |
| 合法目标被拒绝 | `readonly.json` 解析为 `/data/readonly.json`。首条命令对应操作 3，在 Validate 被 ReadOnly 拒绝，无已完成阶段，未创建、写入 0 字节，无目标变化 | 514 |
| 详情与查询 | 命令 2 的详情和关闭后命令 3 的 `explain` 输出一致，指向操作 3。命令 4 的卷查询显示只读、ready、无卷故障。命令 5 的历史仅含两次列表和一次创建拒绝 | 535、780、1091、1150 |
| 正常关机 | 命令 6 对应操作 4，准备回复未声称完成。随后同步确认、设备复位、关闭总线主控，分配和共享计数归零，再发关机请求 | 1197–1204 |

`qmp.jsonl` 第 942 行记录 `guest-shutdown`。`steps.txt` 第 104–109 行记录 PID 34126 自然退出，退出码 0，用时 11437 ms，无超时和宿主强停。确认退出后才重放输入与复核盘面。

### 画面与只读盘面

- 18 张来宾画面均通过独立像素检查与损坏像素反例。按同一副本、启动 ID 和各帧已消费步骤重放，18 组全屏像素一致。另用 Python 标准库核对 QMP 截图次序、帧、步骤、PPM 摘要和两端文件字节。对照锁定 10×20 BDF，在其中 13 张画面复核 903 个字格。
- **提示的局限。** 七种输入都显示 `Input rejected: a diagnostic target path is required.`。非法名称和越卷未给出各自的纠正提示。此次复核确认了实际显示内容，未测量真人能否据此纠正输入。
- 两张盘各 1 GiB。仅在启动前向专用副本预置 `keep.json`，QEMU 两个盘参数均为 `readonly=on`。源盘和副本的退出后 SHA-256 分别与制盘后、预置后的值相同。另逐字节确认副本 DATA 外与源盘一致，提取的 938458624 字节 DATA 与副本对应区间一致。
- 退出后 [FAT 工具](../../../tools/boot/check-fat.sh)只读检查，结果在 `fat-tools-33093-1798549442273652000-26/output/`。mtools 4.0.48-1 只列出 `keep.json`，25 字节与夹具相同，没有 `readonly.json`。dosfstools 4.2-1.2 的 `fsck.fat -n` 返回 0。独立解析根目录和两份分配表，确认另有 DATA 卷标，已分配簇仅为根目录和原文件。
- 共 1 次 VM 启动、1 张源盘、1 张副本。制盘、预置和退出后验证各使用 1 次[锁定镜像](../../../tools/boot/manifest.tsv)，串行、禁止拉取与联网、每次 1 CPU 和 256 MiB。已确认本次 PID、3 个命名容器和两处私有套接字目录均不存在，保留任务盘与运行原件。

本次为脚本驱动的正常只读启动。未覆盖启动首错、容量上限、历史淘汰、小屏来宾、人工体验或安装，未重跑可写主路径和 FileSync 故障来宾。

### 只读专项原件摘要

| 原件 | SHA-256 |
| --- | --- |
| `review-worktree.sha256` | `2e4b07fe0589793aeab8bd74d03631e1ef0021b4b503dedf208fa0c1db4810b9` |
| `image-33093-1798549409914340000-2/inputs/kernel.elf` | `85b97fb150552def48077fdbe7ed1489f9c7405fd9d90b4115ab27f36ea04a8b` |
| `image-33093-1798549409914340000-2/output/disk.raw` | `30a77258989d5e0954d3057ba441f92369ff65073fe27cfa32a24a00f5a34620` |
| `data-33093-1798549417026839000-3/disk.raw` | `a74980fb3c4a55c9370ee439f83c334d9d09ab0862edb597212baf183f8d621c` |
| `data.fat` | `af941942ffe18df8ee5df51656620aadec195bed5a3a48a93b40d6aa1d9806e6` |
| `keep.bin` | `09bb333cd58da0c9bb65a14bb5a03883f7a990fac1966aff82f3d8cac152eb41` |
| `serial.log` | `eedc075fc5cc61d1f87f9b35cd3d857e2646ef9730630a28be05c9b143328296` |
| `qmp.jsonl` | `f694dca05b2fb7fed345e687d32de5c20ec7aab34366c6fb329d0570dc918a0e` |
| `workbench-screen-report.json` | `962f0ee75d83d3de6c4340727dd525b997fd3f9150483d5e030991330e85b0dc` |
| `steps.txt` | `79535bc517adc2b5ab6a5397dced736abdbfda89bc48411727e782a72f7b3b74` |
| 补充复核 `review-offline.txt` | `2ae54190434663ff0f5071e2c8cadb3d048e61031b6fca5af0bb679d8a77ab68` |
| 补充字形记录 `review-glyphs.txt` | `739f10bf285b54d9cf494361f574f8b27d9d1e514a7d598e2e850cc3cf8ca3d9` |

## A2 启动首错专项宿主验证

2026-12-29（Asia/Shanghai），macOS arm64。基线 `e4dbe9a12226b6cadc9009f4444c0cb7798e55a5` 加工作树差异。下表八次运行的 `007.stdout`、`008.stdout` 分别一致。按仓库相对路径 C 顺序对 19 个改动或新增的 Rust 文件执行 `shasum -a 256`，在首行目录保存并复核 `review-source.sha256`。文档随后同步。

### 两种启动失败的操作归属

既有[无卷回归](../../../kernel/src/workbench/tests/diagnostic/failure.rs)从工作台首次加载开始。[本次宿主场景](../../../kernel/src/workbench/tests/diagnostic/startup.rs)先模拟[启动列表请求](../../../kernel/src/file_runtime.rs)，随后加载实际工作台，按[专项手册](../../development/runbooks/diagnostics.md#a2-启动首错专项)执行。两场分别创建内存设备和服务，各用固定测试启动 ID `01010101010101010101010101010101`。

| 观察项 | 无法识别卷 | 识别卷后挂载失败 |
| --- | --- | --- |
| 夹具与守卫 | 向 FAT 后端提供主备 GPT 均为 HeaderCrc 的解析错误，禁止后续块读、写和刷新。未执行 GPT 解析 | 将内存 FAT 主备 BPB 的扇区大小从 512 改为 0，设备保持可写，允许挂载读取，禁止写和刷新 |
| 启动列表 1 | `Corrupt / Mount`，原因含两个 HeaderCrc | `Corrupt / Mount`，原因为 `Fat(Corrupt)` |
| 工作台列表 2 | `Offline / Validate`，显示卷不可用 | `Offline / Validate`，显示卷离线、写入受阻 |
| 文件区 Export | 操作 3 拒绝后，文件区仍显示启动详情，打开指向 1 | 操作 3 拒绝后，文件区显示本次失败，打开指向 3 |
| 终端详情和关闭后的 `explain` | 均指向操作 3 | 均指向操作 3 |
| 关机 4 被拒后的查询 | 卷表为空，从文件区详情取得操作 1 的完整 ID | 卷表唯一记录为 `false, offline, <boot>:1`，按 `failure_operation` 查询首错 |
| 1024×768 画面 | 11 个状态，其中 6 帧核对 269 个字格 | 11 个状态，其中 6 帧核对 242 个字格 |

每场 6 条命令回复、2 条详情，命令号连续。导出目标为 `/data/startup.json`。导出和关机均在 Validate 被 Offline 拒绝，未创建、写入 0 字节、无变化、未确认持久化。关机拒绝后仍为 running，代次为零。查询历史只有上述 4 个操作，无淘汰。最后一次 `explain` 返回启动首错，最后完成阶段仍为 Validate。

[回复检查](../../../xtask/src/vm_workbench/diagnostic_startup/trace.rs)每场拒绝 15 份篡改，包括调换操作、伪报写入、覆盖卷首错及跨启动身份。另从 embedded-graphics 0.8.2 的 `10x20.bdf` 重算 ASCII 32–126 的 95 个字形摘要，逐格解读两份日志并核对状态与详情文字。用合成串口复现过设备探测与服务启动整组换序未被拒绝的问题，[修正后](../../../xtask/src/vm_workbench/diagnostic_startup/markers.rs)相同反例已被拒绝。内存字节流另测主备 BPB 漏改、错误原值、额外改动和长度变化。

### 启动首错宿主运行与原件

命令前缀为 `env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask`。目录相对 `target/`。

| 参数 | 原件目录 | 结果 |
| --- | --- | --- |
| `test --host --workbench-diagnostic-startup` | `xtask-62898-1798550565439758000-0` | 两场通过，共 22 个状态、511 个字格和 30 份回复反例 |
| `test --host --workbench-diagnostic-readonly` | `xtask-63295-1798550571129005000-0` | 18 个状态、903 个字格，38 行 `RO:` 与上轮一致 |
| `check` | `xtask-63784-1798550577212191000-0` | 格式、宿主与内核检查通过 |
| `test --host` | `xtask-64899-1798550596874939000-0` | xtask 94 项、kernel 163 项通过，含 17 项工作台诊断。host-runner 0 项，另 1 项由 AT06 入口执行 |
| `test --host --workbench-diagnostic-failure` | `xtask-67483-1798550617837491000-0` | 13 个状态、299 个字格，29 行 `FS:` 与上轮一致 |
| `test --host --workbench-diagnostic-export` | `xtask-68080-1798550624764448000-0` | 可写主路径 9 条回复、4 组字形、7 份反例通过 |
| `test --host --shell-equivalence` | `xtask-68645-1798550631011463000-0` | AT06 宿主 8 条回复、2 个容量事件通过 |
| `build --profile release --fresh` | `xtask-69166-1798550636899672000-0` | 普通内核静态 ELF 通过，SHA-256 为 `85b97fb150552def48077fdbe7ed1489f9c7405fd9d90b4115ab27f36ea04a8b` |

| 首行目录内原件 | SHA-256 |
| --- | --- |
| `review-source.sha256` | `6cc12c3cdba980019d8392316f587a658210dbdec78fcf6cd68010c755933cef` |
| `a2-no-volume-host.log` | `ba54a3ba736df1ddcd085963301c3f7e2b00669c63b62bb52a3fcef53c07df57` |
| `a2-mount-failure-host.log` | `50319a1c21b0638af4b2fc680752b801aed8a88fb8799ac2f6010f09cac82dd5` |
| `steps.txt` | `595305f7b3334beb91183127c4b4a40aad2e0ccff950d8e68c5cbe558367e315` |

xtask 全目标 Clippy 按警告即错误通过。额外检查内核宿主测试时仍有[三处既有告警](#a2-类型化请求宿主复验)。本轮未运行 QEMU、容器或 GUI，未制盘或读取虚拟盘。真实键鼠、来宾画面、设备行为、进程回收与独立盘面摘要仍待专项验证。既有 T23 记录只用于核对启动标记，不补充本次来宾证据。

## A2 启动首错来宾与故障副本复核

2026-12-29（Asia/Shanghai），macOS arm64。通过。基线 `e4dbe9a12226b6cadc9009f4444c0cb7798e55a5` 加工作树差异，运行前候选树 `bcc127d45d7c313ebf757c1d4cc93faabcb94b57`。`review-worktree.sha256` 记录 27 个变动文件，运行前后分别复核。19 个 Rust 文件与[本专项宿主验证](#a2-启动首错专项宿主验证)的清单一致，文档在复核后更新。

按[启动首错手册](../../development/runbooks/diagnostics.md#a2-启动首错专项)执行一次以下命令，无重试。原件根目录为 `target/xtask-75240-1798550984626267000-0/`。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --vm --workbench-diagnostic-startup
```

普通 release 内核，无注入。使用[固定清单](../../../tools/boot/manifest.tsv)中的 Limine 12.9.4、EDK2、QEMU 11.1.2，x86_64 TCG、pc-q35-11.1、1 vCPU、512 MiB、1024×768。无窗口、无网络。只读引导盘与两张专用副本各 1 GiB 逻辑容量。制盘容器 `radishroot-image-75240-1798550994705719000-2` 只运行一次，使用已缓存的 Linux arm64 镜像，禁止拉取和联网，1 CPU、256 MiB、64 PID。

### 启动首错身份和操作

| 本次来宾 | 无卷 | 已识别卷挂载失败 |
| --- | --- | --- |
| 启动 ID | `512ca2ce1033afcac7e80bcf07639219` | `9aed79fc087fefd6caf968c4dd840d95` |
| 来宾目录 | `boot-75240-1798551006863826000-4` | `boot-75240-1798551027167881000-8` |
| 副本目录 | `data-75240-1798551002489073000-3` | `data-75240-1798551022776527000-7` |
| 探测与首错 | 只读接入，主备 GPT 均为 HeaderCrc。设备请求 3 次，复位确认、总线主控关闭、分配和共享归零，无 DATA 读取。状态 Unavailable | 可写接入，GPT 正常，读取 DATA 首扇区后交给文件服务。挂载报告 `Fat(Corrupt)`，状态 Offline |
| 文件区与终端详情 | 文件区保留操作 1，终端指向操作 3 | 两处都指向本次导出操作 3 |
| 关机拒绝后首错来源 | 卷表空，按文件区详情 ID 查回 1 | 卷表唯一记录为 `false, offline, <boot>:1`，按 `failure_operation` 查回 1 |
| `serial.log` 探测与列表行 | 52–58、75 | 54–63、80 |
| 依次为导出、文件详情、终端详情、解释、关机、卷、历史、首错解释行 | 153、175、207、441、489、801、860、1088 | 158、180、212、448、496、811、871、1099 |

两场各有 6 条命令回复和 2 条详情。服务历史均为启动列表 1、工作台列表 2、导出 3、关机 4。操作 1 在 Validate 后报 `Corrupt / Mount`，其余三次均为 `Offline / Validate`，无创建、写入 0 字节、未确认持久化。目标 `/data/startup.json` 的详情与关闭后的 `explain` 一致。关机被拒后状态仍为 running，未出现平台电源请求。最后查回的首错记录及事件属于各自启动。

### 画面与退出后独立检查

- 每场 11 帧通过独立像素检查及损坏像素反例。另用 Python 标准库逐帧核对 QMP 截图顺序、PPM 摘要、已消费输入、帧与回复先后。按 embedded-graphics 0.8.2 的 `10x20.bdf` 从像素中读取详情、关机和查询结果，完整操作 ID 与串口相符。第二场卷表的 ID 分两行显示，合并后与首错一致。未进行健康卷同盘全屏重放。
- `steps.txt` 第 100–104、149、158–159 行和第 174–178、223、232–235 行分别记录两次运行。QEMU PID 76838 和 77912 分别用时 11062 和 13423 ms，均在观察终点后由宿主终止并等待退出，信号 9，无超时。两次均未自然关机。已核实两个进程、制盘容器及四个私有套接字目录均不存在。
- 引导盘在 `image-75240-1798550994705719000-2/output/disk.raw`。制盘时 `sgdisk` 提示第 2 分区末端未按 2048 扇区对齐，检查未报分区错误。未改动固定布局。读回内核与输入字节一致。启动前分别验证故障制作差异，退出后重算整盘摘要，源盘和对应副本各自未变。
- 两次进程退出后另用 Python 逐字节比较三张盘，并重算源盘 GPT 表头 CRC。无卷副本只有偏移 528、1073741328 两个字节的最低位翻转，与保留的两个扇区补丁一致。挂载失败副本只有偏移 135266316、135269388 两字节从 2 变为 0，主备 BPB 的扇区大小均从 512 变为 0。未修复故障盘，未对故障副本执行 `fsck.fat` 或判定健康。

本项仅验证上述故障下的脚本化工作台、首错归属和退出后盘面。未复核历史淘汰、容量上限、小屏来宾、真人体验或安装。

### 启动首错原件摘要

| 原件 | SHA-256 |
| --- | --- |
| `review-worktree.sha256` | `a7e07aff00581191e2cbc61ac2a17492fb3e98f45daba57b645bf45086e6dad6` |
| `steps.txt` | `0e552932d7f9d54896cc7efea3dcfc50282d8c93334452c64933cc0ecb735a3a` |
| `image-75240-1798550994705719000-2/inputs/kernel.elf` | `85b97fb150552def48077fdbe7ed1489f9c7405fd9d90b4115ab27f36ea04a8b` |
| 引导源盘 | `88dfd98d395b5425309b0b068ba4a70bd39f654c85d4bb274c7a1a00152541e2` |
| 无卷副本 | `25f412c305e9940b4a5185ec2e493f2c2a56872a17e70b7ea786366ce9f29cd5` |
| 挂载失败副本 | `17188b3d05af1970bea7532997c497f5fc0640b60583c81cb1fc8f990dd61462` |
| `boot-75240-1798551006863826000-4/serial.log` | `bc418a6099accc3d4da8ea54dc22cc34b550cc732d85ece0d02441bf089eec68` |
| `boot-75240-1798551006863826000-4/qmp.jsonl` | `a203d3f222fbed50823a8faaa2cc8aedd7f0537b572792801cdcffdcb9f2acf7` |
| `boot-75240-1798551006863826000-4/workbench-screen-report.json` | `1ea8da5f342a5feeba6e23ba6adaa574d2c2923df10830256f5e22b2c784b9dc` |
| `boot-75240-1798551027167881000-8/serial.log` | `19af898cf9f693ad72050298c48000f5a5d7f924eac801baf482309199c0b198` |
| `boot-75240-1798551027167881000-8/qmp.jsonl` | `c41943e1113959970b5ab997665dfdafad2b110a743e14d9662826e260c7fba4` |
| `boot-75240-1798551027167881000-8/workbench-screen-report.json` | `6fba8d479b8680ca01e897f118cd51d51e3ee1601e030e95e22a3646e3d1e8d9` |
| `review-offline.txt` | `a53c2df813d575a891123f41303e901eb8d418cc045a836d8205f77ce3de397c` |
| `review-screens.txt` | `72bac673da867264510324a19bcf0394fa7f79da50b2177c80393986c4672ff7` |

## A2 历史与容量专项宿主验证

2026-12-29（Asia/Shanghai），macOS arm64。基线 `730cbb24b54afeb7abd39c35fa023bc1e3c9d50f` 加工作树差异。下表九次运行的 `007.stdout`、`008.stdout` 分别一致。按仓库相对路径 C 顺序对 19 个变动的 Rust 文件执行 `shasum -a 256`，在首行目录保存并复核 `review-source.sha256`。文档随后同步。

### 两个命令会话与共享服务

[宿主用例](../../../kernel/src/workbench/tests/diagnostic/capacity.rs)按[专项手册](../../development/runbooks/diagnostics.md#a2-历史与容量专项)运行。启动 ID 固定为 `01010101010101010101010101010101`。启动探测与工作台列表分别为操作 1、2。内存 FAT 可写，预置 `keep.json` 后禁止块写，允许关机刷新。第二个 Shell 直接执行预载，日志中 `HC:UART` 标记该会话，未经过 UART 设备。

| 观察项 | 实际结果 |
| --- | --- |
| 第二会话命令 1–260 | 259 次 `ls /` 均为 `InvalidPath / Validate`，对应操作 3–261。`history` 含自身，保留命令 161–260，淘汰 160 条 |
| 文件区命令 1 | Export 目标解析为 `/data/keep.json`，回复 `ResourceLimit`，`evicted_results=0`。没有覆盖确认、旧详情或写入 |
| 图形命令 2、3 | 关注操作 5 得到 `OperationEvicted`，关注当时未分配的 262 得到 `OperationUnavailable`。两者的 `evicted` 都是 5 |
| 图形命令 4–17 | 13 次 `pwd` 后结果队列正好 16 条。显式覆盖预置文件并关注仍保留的 261，回复 `ResourceLimit`，`evicted_results=1` |
| 图形命令 18、19 | `operations` 返回操作 6–261，淘汰 5 条。仅记录数组紧凑编码已有 123551 字节，超过整个快照上限 65536 字节。`history` 保留全部 19 条图形命令，首条为类型化导出的命令表示。此时图形结果累计淘汰 3 条 |
| 图形命令 20 | 前四次导出均无服务编号，代次一直为 0。`shutdown` 取得操作 262，返回 `power-prepared` 且 `power_completed=false` |

1024×768 宿主工作台共核对 9 个状态，其中 7 帧检查 270 个字格。[回复检查](../../../xtask/src/vm_workbench/diagnostic_capacity/trace.rs)拒绝了 21 份篡改，包括混用淘汰计数、错配历史和服务编号、虚报写入及关机完成。另从 embedded-graphics 0.8.2 的 `10x20.bdf` 重算 95 个 ASCII 字形摘要，逐格读回目标、失败原因、淘汰数和卷状态。用 Python 独立核对两端命令号、操作区间、拒绝回复和数组长度。合成输入另测串口编辑或回执缺失、预载与点击交错、结果队列已满时取错帧。

### 历史与容量宿主运行与原件

命令前缀为 `env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask`。目录相对 `target/`。下表的场景行与[启动首错宿主批次](#启动首错宿主运行与原件)逐行比较。

| 参数 | 原件目录 | 结果 |
| --- | --- | --- |
| `test --host --workbench-diagnostic-capacity` | `xtask-95244-1798552400951571000-0` | 260 条预载回复、20 条图形回复、9 个状态和 21 份反例通过 |
| `test --host --workbench-diagnostic-startup` | `xtask-95676-1798552406916617000-0` | 两场通过，`NV:`、`MF:` 各 26 行与上轮一致 |
| `test --host --workbench-diagnostic-readonly` | `xtask-96154-1798552412888128000-0` | 通过，38 行 `RO:` 与上轮一致 |
| `check` | `xtask-96501-1798552417824534000-0` | 格式、宿主与内核检查通过 |
| `test --host` | `xtask-97463-1798552435639005000-0` | xtask 101 项、kernel 164 项通过，含 18 项工作台诊断。host-runner 0 项，另 1 项由 AT06 入口执行 |
| `test --host --workbench-diagnostic-failure` | `xtask-98354-1798552451342921000-0` | 通过，29 行 `FS:` 与上轮一致 |
| `test --host --workbench-diagnostic-export` | `xtask-98748-1798552457587322000-0` | 可写主路径 9 条回复、4 组字形、7 份反例通过 |
| `test --host --shell-equivalence` | `xtask-99101-1798552462788997000-0` | AT06 宿主 8 条回复、2 个容量事件通过 |
| `build --profile release --fresh` | `xtask-99433-1798552467539274000-0` | 普通内核静态 ELF 通过，SHA-256 为 `85b97fb150552def48077fdbe7ed1489f9c7405fd9d90b4115ab27f36ea04a8b` |

| 首行目录内原件 | SHA-256 |
| --- | --- |
| `review-source.sha256` | `ae7762873f6382a9ed62fd00ca2552762791c214dc65e2cbbfd6c34bc9928aa5` |
| `a2-capacity-host.log` | `0eecbc4ffa8be290f31cc9daef08fb243351bafbdd2982ec645e67f137405fef` |
| `steps.txt` | `ced076d38411f08472e48317440ad4a341ab1b6c3310c2dae9fa971861fc44d2` |

xtask 全目标 Clippy 按警告即错误通过。额外检查内核宿主测试时仍有[三处既有告警](#a2-类型化请求宿主复验)。本轮未运行 QEMU、容器或 GUI，未制盘或读盘。真实串口与键鼠、画面、大回复耗时、设备 I/O、自然关机与退出后独立复核仍待验证。

## A2 历史与容量来宾与独立读盘

2026-12-29（Asia/Shanghai），macOS arm64。通过。基线 `730cbb24b54afeb7abd39c35fa023bc1e3c9d50f` 加工作树差异，运行前候选树 `2db7b94d99c091441628e9c384204092e8beeda4`。运行前后核对 `review-worktree.sha256` 中 27 个文件，19 个 Rust 文件与[专项宿主验证](#a2-历史与容量专项宿主验证)一致。文档在复核后更新。

按[专项手册](../../development/runbooks/diagnostics.md#a2-历史与容量专项)执行一次，无重试。原件在 `target/xtask-9444-1798552953578525000-0/`，来宾目录为 `boot-9444-1798552972724379000-5`，启动 ID 为 `aea691d897c8697fc20e70e1c1695b04`。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 CARGO_NET_OFFLINE=true cargo +nightly-2026-10-13 xtask test --vm --workbench-diagnostic-capacity
```

普通 release 内核，无注入。[固定清单](../../../tools/boot/manifest.tsv)使用 Limine 12.9.4、EDK2、QEMU 11.1.2、x86_64 TCG、pc-q35-11.1、1 vCPU、512 MiB、1024×768，无窗口、无网络。只读引导盘和专用可写 DATA 副本各 1 GiB 逻辑容量。制盘、预置与退出后验证按顺序各运行一次本地 Linux arm64 Debian 镜像，禁止拉取和联网，每次 1 CPU、256 MiB、64 PID。

### 历史归属与快照超限

| 观察点 | 来宾结果 | `serial.log` 行号 |
| --- | --- | --- |
| 启动与预载 | 卷可写，启动和工作台列表分别为操作 1、2。初始帧后 COM1 分批送入 1303 字节。259 次 `ls /` 均为卷外校验失败，操作 3–261。`history` 含自身，保留命令 161–260，淘汰 160 条。最后回执早于第一次点击 | 59–79、89–2692、2699 |
| 文件区 Export | 目标 `/data/keep.json` 已存在，快照超限返回 `ResourceLimit`，结果淘汰数 0。未进入覆盖确认，文件区提示未写入 | 2749、2753–2755 |
| 图形终端关注操作 | 目标 `focus.json`，关注 5 得到 `OperationEvicted`，关注当时未分配的 262 得到 `OperationUnavailable`。两次均报告服务记录淘汰 5 条 | 3107–3109、3441–3444 |
| 显式覆盖 | 13 次 `pwd` 后结果 16/16。指定 `--overwrite keep.json` 并关注仍保留的 261，快照仍超限，结果淘汰数 1 | 3735–3738、4127–4130 |
| `operations` | 保留操作 6–261，均为 List / Validate / Failed，写入 0 字节。仅记录数组紧凑编码已有 123551 字节，超过快照上限 65536 字节。图形结果淘汰数 2 | 4186–4187 |
| 图形 `history` | 保留命令 1–19，图形历史淘汰 0 条，图形结果淘汰 3 条。首条为文件区类型化导出的命令表示，无 COM1 预载命令 | 4228–4231 |
| 关机 | 四次拒绝均无服务编号。命令 20 的关机准备取得操作 262，回复入队后结果淘汰数增至 4。同步已确认，设备复位、总线主控关闭、分配与共享归零，发出平台关机请求 | 4276–4283 |

独立复核了逐字节编辑、提交和接收回执。仅统一启动 ID 后，260 条串口与 20 条图形回复均与宿主输出逐条相同。9 组截图按 QMP 顺序核对摘要、帧、已消费输入和命令数，均通过独立像素检查与损坏像素反例。另用 embedded-graphics 0.8.2 的 `10x20.bdf` 从 PPM 读回标题、目标、失败原因和换行编号。操作首屏可见 6–21，图形历史首屏可见 1–15，全集以串口为据。文件区保留自身的未写入提示，终端另显当前命令结果。图形步骤未含 COM1 预载，未作同盘全屏重放。

### 历史与容量退出和盘面

- `qmp.jsonl` 第 9、1205 行的 DATA 统计分别取自预载前和关机命令前。两次均为 204 次读、412672 字节，写入与刷新次数均为 0。此区间不含关机同步。第 1242 行为 `guest-shutdown`。`steps.txt` 第 101–109 行记录 QEMU PID 10374，运行 16210 ms，自然退出码 0，无超时。已复核该进程、三个任务容器及两个私有套接字目录均已回收。
- 引导盘 `image-9444-1798552961455086000-2/output/disk.raw` 与副本 `data-9444-1798552968418414000-3/disk.raw` 的整盘 SHA-256 分别与启动前一致。制盘时 `sgdisk` 提示第 2 分区末端未按 2048 扇区对齐，检查未报分区错误，沿用固定布局。引导盘内核读回与输入字节一致。
- `steps.txt` 第 147–166 行记录退出后摘要和只读容器核验。`fat-tools-9444-1798552993215323000-8/output/` 保留 mtools 读回及 `fsck.fat -n` 结果，退出码 0。另逐字节核对 DATA 外区域与源盘一致，DATA 的 938458624 字节与独立提取一致。两份 FAT 表相同。除卷标外，根目录只有 `keep.json`，簇 3 的 28 字节与预置和读回相同，无 `focus.json`。

本次覆盖同启动关注对象拒绝与超限保护。本场未生成报告，不能据此认定带关注操作或历史缺口的导出成功。未验证跨启动 ID、小屏来宾、人工体验或安装。

### 历史与容量原件摘要

| 原件 | SHA-256 |
| --- | --- |
| `review-worktree.sha256` | `ba697a650fbfb5671f94ae80de2ec7875f714b657fb3ecfbfac5c7c066c22b6c` |
| `steps.txt` | `6eeb041e5f9fb53bab9112cf4fe596e351d5ff9f20c58e0d1879d0def5e562f4` |
| `image-9444-1798552961455086000-2/inputs/kernel.elf` | `85b97fb150552def48077fdbe7ed1489f9c7405fd9d90b4115ab27f36ea04a8b` |
| `image-9444-1798552961455086000-2/output/disk.raw` | `b1e32504ada6461bead0c26a6de875d6e00d2f30da8f4250af18eb308fb05ea1` |
| `data-9444-1798552968418414000-3/disk.raw` | `192449b654a9bd4b2404287a151b343080c259a58b7e4436a341afdbf3382bf8` |
| `boot-9444-1798552972724379000-5/console-input.bin` | `a3dbbd5870ae336ba1ff0738a8a38a800442b1f0ae77852054e5c1b02117cdab` |
| `boot-9444-1798552972724379000-5/serial.log` | `67b2d22db02959509a653820f14d972a0167f80c6d3df5223e2817b2a1e90e2a` |
| `boot-9444-1798552972724379000-5/qmp.jsonl` | `5270f0f2c14ed46fca3bc72442be2c89d89f4df7f682ecd1c09618cc89469d21` |
| `boot-9444-1798552972724379000-5/workbench-screen-report.json` | `55746cc3e9c59ac9c0abea0e1a30c5641b93cdd5f7c3cb2686b48def3ea8a582` |
| `review-screens.txt` | `ebf4d0d15ce4b43ce959b8ba979db9f1733535295a0276cef5385d549735649e` |
| `review-offline.txt` | `db8e5a23cd56732faf12121b245246e97706f9a383df1b11a014f2a0c9d418c1` |
