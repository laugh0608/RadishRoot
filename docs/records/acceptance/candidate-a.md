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
