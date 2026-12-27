---
maintenance: living
---

# 同盘循环、安装与交接复验

先核对[环境要求](../environment.md)、[授权与隔离](../../governance/agent-collaboration.md#系统与虚拟机操作)。以下命令按场景选用，启动数和时限用于估算，运行结论见[验收记录](../../records/README.md)。

## T25 AT21 同盘关机与隔离中断

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --power-cycles --timeout-secs 60
```

普通 release 内核在同一张专用 DATA 上启动 20 次。每轮通过 COM1 读出上次关机前的 32 字节标识，覆盖为本次启动身份，再执行 `shutdown`。来宾确认同步、停用设备并释放 DMA 后请求关机。QMP 须观察到 `guest-shutdown`。进程退出后，用 mtools 独立核对精确路径、标识和 2 MiB + 17 字节的固定源文件，用 `fsck.fat -n` 检查结构，再比较 DATA 外区域。每轮的标识、整盘 SHA-256 和读盘输出路径记入运行目录的 `steps.txt`。

第 21 次在末轮 DATA 的独立副本上执行 `cp source.bin replace.bin`。观察到正在复制且已有部分字节被接受时，仅强制结束该 QEMU 进程组并回收，核对 SIGKILL、最后完整帧及尚未返回的命令。离线保留目录、目标读回、FAT 检查各自的输出及退出码，并复核正常盘摘要。中断时的已接受字节和断后可读内容分别记录。安装后的循环验收归属 M5。

## T28 发行打包与单盘启动

在仓库根目录使用项目工具链、离线缓存、[引导清单](../../../tools/boot/manifest.tsv)和本地锁定的 Debian 工具镜像。下面两条命令分别新建一份产物。日常打包用第一条，验收候选用第二条。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask package
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask package --test-boot --timeout-secs 60
```

[打包实现](../../../xtask/src/package.rs)使用全新普通 release 构建，沿用 `image` 制盘和 ESP 读回。[盘面检查](../../../xtask/src/package/layout.rs)按锁定位置验证保护 MBR、两份 GPT 头和数组的 CRC、磁盘身份、两表一致性、分区类型及边界。即使一份表可恢复，打包仍拒绝降级盘。宿主整盘比较后，用只读 mtools 和 `fsck.fat -n` 核对最终镜像的 DATA 为空且结构有效。

`--test-boot` 仅从本次 `system.img` 以单张只读 VirtIO 盘启动，启动前校验新复制的 UEFI 变量。工作台必须在输入前成功列出空目录。复用 T12 的只读按键流程执行 `sync` 和 `shutdown`，核对图形帧、真实设备、同步回复、QMP 关机原因与自然退出。普通打包不启动 QEMU。两种模式均保留 `run=` 下的分步日志，启动验收另存 `boot-*/` 的串口、QMP、帧和 VARS。

成功时取 `package=` 打印的 `target/xtask-*/package/`，只使用同一次运行的四个文件。中间的 `image=` 指向本次制盘原件。

| 文件 | 读取约定 |
| --- | --- |
| `system.img` | 1 GiB raw，512 字节扇区，ESP 与 DATA 末端 LBA 均为包含端点 |
| `manifest.json` | `schema_version=1`。工作区版本来自 Cargo，`source.commit` 为 HEAD，`dirty` 表示工作树存在改动。另记 release 内核、工具和引导身份、镜像布局与摘要、启动目标。仅实际通过启动检查才写 `boot_test=passed`，普通打包为 `not_run` |
| `sources.sha256` | 相对仓库根的源码摘要。包括 Cargo 配置、锁文件、工具链、三个工作区包和 `tools/boot/` 中由 Git 列出的已跟踪及未忽略的新文件。打包前后核对两次。工作树有改动时，单凭 HEAD 无法复原候选 |
| `SHA256SUMS` | 覆盖以上三件。在产物目录执行 `shasum -a 256 -c SHA256SUMS`。核对本地源码时，在仓库根使用 `shasum -a 256 -c "$PACKAGE_DIR/sources.sha256"`，其中 `PACKAGE_DIR` 取上述完整路径 |

固定产物名，不接受目标盘、外部镜像或输出路径。每轮先写本次运行的 `package.partial/`，清单读回和全盘摘要复查通过后在同一目录改名。参数错误返回 2，构建、身份、校验或启动失败返回 1。子进程默认上限 120 秒，可设 1–3600 秒，无窗口启动另取 60 秒上限。超时并成功回收返回 124，回收失败按真实错误报告。失败时保留现场，不复用半成品。完整安装、来源信任与发行授权另行验收。[T28 验收记录](../../records/acceptance/m5.md#266-t28-发行镜像与单盘启动验收)

## T29 离线安装与目标保护

`verify-install` 使用[已锁定的 Alpine 3.25.0 virt x86_64](../../governance/licensing-and-sources.md#t29-linux-live-来源与许可)和现有 QEMU、固件。须已按任务授权将未改动的官方 ISO 放到仓库的 `work/t29-live/alpine-virt-3.25.0-x86_64.iso`。入口只读本地文件，不联网。宿主使用支持读取 ISO 和生成 newc 的 bsdtar，本机由 macOS 的 `tar` 提供。运行前核对剩余空间、目标、预计耗时与本轮专用盘授权。

在仓库根设置 `PACKAGE_DIR` 为同一次 T28 的 `target/xtask-*/package` 实际路径，`IMAGE_SHA256` 为从独立验收记录取得的 64 位小写十六进制镜像摘要。不要从待验证包现算摘要作为信任依据。T28 的来源清单允许描述含本地差异的构建，整盘摘要限定本次要写入的字节，未提供签名认证。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask verify-install --package "$PACKAGE_DIR" --sha256 "$IMAGE_SHA256" --timeout-secs 600
```

1. [来源核对](../../../xtask/src/install/source.rs)只读取仓库内真实的四文件包，拒绝目录跳转、链接和非普通文件。把文件复制到本轮 `run=/.../target/xtask-*/` 下的 `input/`，逐项核对固定清单、v1 盘面描述、独立预期摘要和双份 GPT。外部清单不提供路径。源不合格时不创建目标。
2. [Live 装配](../../../xtask/src/install/live.rs)提取并校验内核与 initramfs。追加部署脚本和本轮参数，使用全新 UEFI 变量、QEMU TCG 单核 512 MiB、无网络，从内存启动。唯一可写的来宾数据盘为本轮独占新建的 `target.raw`。宿主先核对文件身份与空白摘要，再显示目标路径、标识及容量。命令不接收目标盘路径。
3. [来宾部署脚本](../../../tools/boot/live-init.sh)以 PID 1 运行，核对两张 VirtIO 整盘的唯一序列号、只读状态和容量。只读源为 `RR-T29-SOURCE`，可写目标为 `RR-T29-TARGET`。逐字节读完整盘计算 SHA-256，要求源与预期相同、目标为 1 GiB 全零。随后执行 `dd conv=fsync`、`blockdev --flushbufs`，重新读取目标计算摘要。两盘均不挂载。
4. [宿主验收](../../../xtask/src/install.rs)要求来宾正常退出、串口证据完整且顺序正确，重新核对文件身份、源与目标摘要、完整字节和目标 GPT。只有通过后才输出 `installed=`。保留 `steps.txt`、`install.log`、`rr-plan`、`live.initrd`、`input/`、固件副本和目标盘。

参数错误返回 2，校验、运行或证据失败返回 1，超时且已回收返回 124。该命令默认每个子进程 600 秒，显式时限仍受来宾上限 600 秒约束。来宾 `FAIL` 记录阶段，`writes=none` 表示未开始写入，`possible` 表示可能已有修改。日志缺失或中断时不假设未写入。保留原盘，重试必须新建专用盘。移除介质后的独立启动由 T30 验收。[T29 实测与限制](../../records/acceptance/m5.md#267-t29-linux-live-安装与目标保护)

## T30 安装失败与独立启动验收

沿用 [T29 的包路径和独立摘要](#t29-离线安装与目标保护)。`INSTALLED_DISK` 取正常安装输出的 `installed=` 路径，保留同目录的 `steps.txt`、`install.log`。先核对本轮专用盘、QEMU、离线 FAT 工具容器与故障注入授权。以下是两个独立入口，每次只运行选定的一项。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask verify-install --installed "$INSTALLED_DISK" --sha256 "$IMAGE_SHA256"
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask verify-install --package "$PACKAGE_DIR" --sha256 "$IMAGE_SHA256" --case "$CASE"
```

**AT19 独立启动。** [安装盘入口](../../../xtask/src/install/installed.rs)只接受本仓库 `target/xtask-*/target.raw` 的独占普通文件。核对安装成功记录、来宾阶段、整盘 SHA-256 和 GPT 后复制。记录用于关联本地运行，可信摘要仍由调用方提供。四次无窗口启动各用全新 UEFI 变量和一张 VirtIO 盘，每次最多 60 秒，无 Linux 内核、初始内存盘、源盘或开发引导盘。

1. 只读启动原样副本。核对空工作台、同步、关机及盘面未变。
2. 另一副本离线向 DATA 写入固定夹具，复用[扩展文件工作流](workbench.md#t18-自动演示与独立读盘)。正常关机后用独立工具读盘，再用同盘只读重启，核对结果及盘面。
3. 第三份副本在 DATA 内构造近满 FAT 卷。用原系统验证复制失败详情与电源保护。宿主收到预期证据后回收来宾，离线检查 FAT、文件与最后一簇。该轮与正常关机分开计。原盘和 DATA 之外的字节必须保持不变。

**AT20 安装失败。** [用例实现](../../../xtask/src/install/trials.rs)为每个 `CASE` 单独准备本轮输入与设备映射，使用同一部署脚本，安装来宾上限 600 秒。前四项必须记录指定阶段的 `writes=none`、关机及源与目标摘要未变。入口拒绝外部 `--target`。

| CASE | 故障与判据 |
| --- | --- |
| `source-as-target` | 源和目标映射到同一个只读源副本，目标身份检查拒绝。核对实际映射的文件，不另建空白盘。 |
| `nonempty` | 仅目标末字节非零，全零检查拒绝。 |
| `wrong-size` | 目标比规定容量少一个扇区，身份检查拒绝。 |
| `bad-source` | 通过包校验后翻转源副本最后一位，来宾源摘要检查拒绝。 |
| `interrupt` | 串口进入写入，且 QMP 观察到目标写计数达到 1 MiB、低于整盘容量时，终止本轮安装来宾。必须缺少成功记录、首 MiB 与源相同且非全零、末扇区仍全零，原路径排他创建失败且失败盘摘要不变。 |

带 `--case` 返回 0 仅表示预期失败得到证实，记录 `installed=false`。缺少证据、阶段不符或出现意外成功均判失败。保留中断盘和日志，另用不带 `--case` 的 T29 命令新建空白盘重装，再对新 `installed=` 路径复验 AT19。不得复用中断盘或自动重试。[实测与留存材料](../../records/acceptance/m5.md#268-t30-安装失败与独立启动验收)

## T31 内部候选交接

按[内部候选操作与交接](../delivery.md)核对环境、运行步骤与故障恢复。交接时保留同一轮四文件包、独立摘要、完整制盘输出和启动记录。由[报告生成器](../../../scripts/prepare-acceptance.py)复核输入，在 `target/` 下另建目录，生成声明索引和空白验收表。此步骤使用 Python 3.11+ 标准库与 Git，Git 子命令每次最多 30 秒。参数错误返回 2，核对或输出失败返回 1，失败目录不作有效材料。原有仓库治理检查仍可用 Python 3.10+。

[本地核对证据](../../records/acceptance/m5.md#269-t31-内部交付材料与复验报告) · [许可与装配边界](../../governance/licensing-and-sources.md#t31-内部交付材料核对)

## T32 安装后 AT21 同盘关机与隔离中断

仅在已确认 20 轮正常启动和一次隔离中断后执行。取[正常安装](#t29-离线安装与目标保护)的 `installed=` 原盘路径和该候选的独立镜像摘要。此入口不叠加 [AT19 四次启动](#t30-安装失败与独立启动验收)。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask verify-install --installed "$INSTALLED_DISK" --sha256 "$IMAGE_SHA256" --power-cycles --timeout-secs 60
```

[安装输入核对](../../../xtask/src/install/installed.rs)复用成功回执、完整串口、独占普通文件、整盘摘要与 GPT 校验。禁止传入目标、选择安装负例或改变轮数。与[开发盘 AT21](#t25-at21-同盘关机与隔离中断)共用[循环与断言](../../../xtask/src/vm_workbench/at21.rs)。每次只接入本轮可写安装盘副本，使用全新 VARS，无开发引导盘、Linux 内核、内存盘或源设备。每次启动最多 60 秒。

1. 在独立副本的 DATA 预置 `source.bin` 和初值为 32 个零字符的 `cycle.txt`。每轮读上次标记，写本次启动 ID 后关机。逐轮核对输入、命令回复、同步、停止设备、来宾关机和自然退出，再由工具容器读回文件并核对 DATA 外字节。20 条 `at21_cycle=` 必须连续。
2. 从末轮盘另复制整盘。仅在 `cp source.bin replace.bin` 已接受部分字节且尚未返回时终止该隔离来宾。记录截断前最后一帧、SIGKILL、离线目录、复制读回与文件系统检查各自的退出码，独立核对正常盘摘要。此观察不计为正常关机，也不能证明断电一致性。
3. 所有步骤满足且原安装盘摘要不变才记录 `installed_cycles=verified`。失败时保留运行目录，禁止续接轮次或自动重试。单批 21 次无窗口启动、22 个离线工具容器。最终报告要绑定同一干净候选。
