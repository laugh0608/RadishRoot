---
maintenance: normative
---

# 内部候选操作与交接

供受控宿主上的构建者和独立复验者使用。先确定要验的 Git 提交，再在本地装配。每份包有自己的镜像摘要，重建时保留新的一整套记录。产品边界见[首版交付包](../topics/installation-lifecycle.md#首版交付包)，对外提供材料前另按[许可与来源](../governance/licensing-and-sources.md#t31-内部交付材料核对)审查。

## 1. 从干净的工作目录开始

使用目标提交的干净 Git 检出，在仓库根逐段执行。先核对主机、存储空间、工具与本轮允许的启动次数、故障注入和留存范围。没有相应授权时停在该操作之前。所有文件任务只用合成数据和新建虚拟盘。命令示例采用 macOS arm64，来宾为 x86_64。

| 所需输入 | 身份与准备 |
| --- | --- |
| 源码与原创许可 | 保留完整提交、[LICENSE](../../LICENSE) 和下列材料。版本取 [Cargo.toml](../../Cargo.toml)。`git rev-parse HEAD` 必须等于选定提交，`git status --porcelain=v1 -uall` 应无输出。 |
| 编译与依赖 | [rust-toolchain.toml](../../rust-toolchain.toml) 锁定 nightly、组件和裸机目标。[Cargo.lock](../../Cargo.lock) 锁定 registry 摘要与 Git commit。[Cargo 别名](../../.cargo/config.toml) 强制 locked、offline。预先准备本检出的 `work/cargo-home/`，含 Git 依赖。首次准备见 [T01](runbooks/build-boot.md#t01-本地入口)、[T02](runbooks/build-boot.md#t02-镜像与串口入口)。 |
| 制盘与离线读盘 | 使用本机已存在的 Docker 引擎与[锁定工具镜像](../../tools/boot/manifest.tsv)。镜像 ID 必须匹配，构建输入见[配方](../../tools/debian-image/Dockerfile)与[环境清单](../records/environment/setup.md#26-本地-debian-工具镜像构建与验收)。容器禁用网络，不自动拉取。 |
| 引导与虚拟机 | 使用同一清单中的 Limine 原归档、EFI 和两份声明，位于 `work/t02-assets/`。QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU、512 MiB、1024 × 768，核对已装 code 和 VARS 模板。每轮使用独立变量副本。 |
| 仅安装需要 | 按[固定来源及摘要](../governance/licensing-and-sources.md#t29-linux-live-来源与许可)确认原 ISO 已放入 `work/t29-live/alpine-virt-3.25.0-x86_64.iso`。macOS 的 bsdtar 提取两个白名单成员，xtask 组合内存启动材料。 |
| 复验辅助 | Git、shasum、宿主进程组管理工具。交接报告用 Python 3.11+ 标准库读取 TOML。人工演示需要 Cocoa，宿主模拟器的可选 SDL 环境见[图形与输入](runbooks/build-boot.md#t07-图形与输入入口)。 |

缺项时根据锁定清单单独安排准备。不要运行 CI 安装步骤、切换到浮动版本或覆盖旧材料。以下命令复用当前缓存。每个终端会话在仓库根定义一次函数，仅为子进程设置环境。

```sh
rr_xtask() {
  env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask "$@"
}
git rev-parse HEAD
git status --porcelain=v1 -uall
df -h .
python3 -B scripts/check-repo.py
python3 -B scripts/fetch-boot-assets.py
rr_xtask help
rr_xtask check
rr_xtask test --host
rr_xtask test --host --shell-equivalence
rr_xtask build --profile release --fresh
```

无 `--download` 的资产脚本仅校验已有归档并补齐缺失的固定成员。逐条确认退出码和日志。编译结果为 ELF，制盘后还要核对实际从 ESP 读回的内核。构建和验证类 xtask 运行保留 `run=` 下的 `steps.txt` 和分步输出。

## 2. 打包并核对候选

```sh
rr_xtask package --test-boot --timeout-secs 60
```

本轮创建 1 GiB 系统盘及独立包，用两个离线工具容器和一次只读单盘启动核对空 DATA、同步和关机。取最终的 `package=` 路径作为 `PACKAGE_DIR`，保留同一 `run=` 下的制盘读回、帧、串口和 QMP。目录必须留在原位置。`image=` 指向本轮制盘原件，`package.partial` 不能交接。更多判据见[打包与单盘启动](runbooks/installation.md#t28-发行打包与单盘启动)。

构建者在可信打包现场核对 `system.img sha256=` 与 `steps.txt`、成盘读回，单独记录以下摘要和完整 Git 提交。复验者从该记录取得 `CHECKSUMS_SHA256` 和 `IMAGE_SHA256`，分别对应 `SHA256SUMS` 与 `system.img`。禁止用待验材料临时产生的值作为独立预期。摘要用于识别字节，未提供签名认证。

```sh
shasum -a 256 "${PACKAGE_DIR:?}/SHA256SUMS" "$PACKAGE_DIR/system.img"
```

复验者在同一受控检出运行[交接材料生成器](../../scripts/prepare-acceptance.py)。对重建的另一份包使用该次独立记录。

```sh
python3 -B scripts/prepare-acceptance.py --package "${PACKAGE_DIR:?}" --checksums-sha256 "${CHECKSUMS_SHA256:?}"
```

- 只接受同一检出下成功完成启动核对的四文件包。先核对清单自身及三个固定文件的实际字节，按 Git 枚举构建输入，核对当前 HEAD、`source.dirty=false`、依赖与许可、打包记录、内核和 EFI 读回。构建输入及许可目录不得有差异。工作区的文档修订用报告中的 MVP 规划摘要区分，最终候选仍要求全树干净。
- 仅在退出 0 并输出 `acceptance=` 时使用该次新建的 `target/acceptance-*/`。其中 `third-party.tsv` 列出随盘和宿主声明，`acceptance-report.md` 记录身份、清单与空白 AT 表。保留原包及同级证据，勿把附加文件写进包。生成器读取已有记录，不重新启动、安装或挂载文件系统。
- **AT23 对照**。仅将独立记录中清单摘要的首位改成另一位合法小写十六进制字符，作为参数再运行一次。应退出 1，提示 `SHA256SUMS` 不符且没有有效报告。记录正反例、命令、日志与退出码。之后继续使用原始预期值。

### 文档提交后的候选核对

保留原清单和空白表，在副本中填写实测报告。即使后续只提交了文档，生成器也会拒绝 `source.commit` 与当前 HEAD 不同的包。查阅历史证据时，按报告中的提交号核对当时的 MVP 规划摘要。不要把文档提交号回填到既有包或验收记录。

后续补做人工演示时，分别记录实际检出提交和原候选。先核对工作树、两次提交之间的文件差异、锁定环境及制盘读回的 release 内核摘要。只有证据可对应时才把人工观察与原候选并列。若需重新生成交接材料，使用原打包提交及该次完整目录，或在新候选上重新打包、核验并单独建表。

## 3. 安装并从安装盘独立启动

```sh
rr_xtask verify-install --package "${PACKAGE_DIR:?}" --sha256 "${IMAGE_SHA256:?}" --timeout-secs 600
```

安装会实际写盘。只读源为 `RR-T29-SOURCE`，目标为本次新建的 1 GiB 全零 `RR-T29-TARGET`。确认日志中的身份、容量与新路径。工具不支持传入目标。必须依次看到来宾源和空白核对、写入、刷新、读回、关机，随后由宿主复核完整字节、摘要和 GPT。

成功行形如 `installed=…/target.raw sha256=…`。仅将 `installed=` 与末尾 ` sha256=` 之间的完整路径赋给 `INSTALLED_DISK`。`IMAGE_SHA256` 继续使用打包现场的独立记录。原盘及同目录的 `steps.txt`、`install.log` 一起留在原位，缺少成功回执时停止。

```sh
rr_xtask verify-install --installed "${INSTALLED_DISK:?}" --sha256 "${IMAGE_SHA256:?}"
```

编排自动移除安装输入，分别用原样、正常工作和近满卷副本，执行四次无窗口单盘启动。核对 `installed_path=verified`、正常关机、独立 FAT 读回、同盘重开及隔离失败盘。每次启动最多 60 秒。原盘只用于复制与核对。完整 AT20 另按[五项失败用例与重装步骤](runbooks/installation.md#t30-安装失败与独立启动验收)执行，写入中断需要单独覆盖该动作的授权。

另行确认 20 轮关机和一次隔离中断后，在同一候选的成功安装原盘上执行以下命令。核对 20 条连续的 `at21_cycle=`、独立中断观察与 `installed_cycles=verified`，详见[安装后 AT21 判据](runbooks/installation.md#t32-安装后-at21-同盘关机与隔离中断)。失败后保留本轮全部副本与记录，不续接未完成的轮次。

```sh
rr_xtask verify-install --installed "${INSTALLED_DISK:?}" --sha256 "${IMAGE_SHA256:?}" --power-cycles --timeout-secs 60
```

## 4. 在工作台核对文件与操作

安装盘验收使用自动键鼠输入。无窗口开发演示 `rr_xtask demo --timeout-secs 60` 与安装盘的扩展工作流共用操作步骤。人工观察另用 `rr_xtask demo --gui --timeout-secs 300`，按[两窗人工清单](runbooks/workbench.md#t13-cocoa-人工演示入口与清单)等待每个取帧提示。两个开发入口各自新建引导盘和 DATA 副本，不能填作安装盘证据。

1. 在终端输入 `write /data/hello.txt "hello RadishRoot"`。文件区自动刷新，选中 `hello.txt`，打开 `Details` 核对两端操作 ID。再次输入完整命令 `write /data/hello.txt "hello RadishRoot"`，应显示 `AlreadyExists`，原内容不变。
2. 仅[扩展自动工作流](runbooks/workbench.md#t18-自动演示与独立读盘)预置 `archive`，核对新建目录、复制、改名、从结果定位、预览与失效引用。对照离线读回的 `hello.txt` 和 `archive/kept.txt`，两份内容均应为原来的 16 字节。Cocoa 人工流程只新增 `hello.txt`，按提示核对详情、焦点和冲突后关机。
3. 正常使用 `shutdown`，等待来宾退出和独立读盘。重开后用 `ls /data`、`cat /data/hello.txt` 检查内容。上次启动的操作 ID 应返回 `ForeignBoot`。操作详情以本次启动为界。

## 5. 故障处理与交接

| 观察 | 处理 |
| --- | --- |
| 参数、环境、校验或超时错误 | 参数错误返回 2，检查失败返回 1，xtask 子进程超时并成功回收返回 124。先核对出错阶段与日志。未确认进程退出时禁止挂载、修改或清理盘。 |
| 安装在写前拒绝 | 对照 `identity`、`source`、`blank` 和 `writes=none`，再核对源与目标前后摘要。带 `--case` 的成功仅表示预期失败得到证实。 |
| 已写、状态未知、缺少读回或安装回执 | 原地保留失败盘、串口和 QMP，记录最后确认阶段，禁止续写或自动重试。核对原因后用新的空白盘重装并重做独立启动。 |
| 复制失败或电源请求被拒 | 记录首错、上个完成阶段、已接受字节、目标状态和同步结果。用离线读回确认实际影响。不要把已接受字节当作文件最终长度，也不要把强制结束计作正常关机。 |

按[正常与功能验收](../mvp-plan.md#16-验收矩阵与需求追踪)及[故障验收与证据要求](../mvp-plan.md#17-故障验收材料与证据)逐行补充候选、实际命令、环境、夹具、启动 ID、截图、日志、独立读回与人工观察。未验结论留空，阻塞及失败写明原因。开发盘的[电源循环](runbooks/installation.md#t25-at21-同盘关机与隔离中断)不能抵扣安装后的同盘 20 轮。复核 P0 / P1、P2 处置、许可与材料同源性后再作最终评审。保留受控目录及报告，任何外发另行确认。

## 运行材料留存与清理

`help` 和 `prune` 不生成上述 `run=` 目录。完成交接后先核对[原件与留存索引](../records/evidence.md)。任何清理前都要排除活动任务、虚拟盘、交接包及未归档证据，先审阅完整路径、用途和保留清单。

只预览时使用 `rr_xtask prune --dry-run`。默认 `--keep 5` 按目录修改时间保留最近五组；没有 `--dry-run` 会实际删除符合条件的旧目录。预览中的 `deleted` 和 `freed_mib` 为候选数量及逻辑大小，不能视作实际回收。扫描范围见[清理实现](../../xtask/src/prune.rs)，仅识别 `docs/`、`evidence/` 下可读取的 md、txt、json、log、sh、py 文本中完整的三段数字运行名。单独保存在 HTML、验收报告目录或缩写中的引用无法保护原件。

预览与执行之间存在状态变化的可能。实际删除另行取得精确范围授权，执行前重核目标与保留集。只要存在任务外目录、活跃进程或归属不明的候选，就停止该次批量清理。
