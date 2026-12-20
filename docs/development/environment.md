# 开发环境清单与安装候选

盘点日期：2026-10-14；工具文件操作、正常 Homebrew 方案及安装后核验：2026-10-19；T01–T06 验证与 M0 收口：2026-10-25（Asia/Shanghai）；对应 MVP 文档 2.0。本文维护环境事实、精确候选和验证方法；任务进度、下一步和授权停止线只看[当前状态](../status/current.md)。本机盘点与上游元数据核对不代表安装、编译或运行成功；QEMU 与指定 Rust nightly 均已由用户安装，实际核验范围见第 2.8–2.17 节。

## 1. 本机实测

检查范围为 PATH、Rust 已安装工具链、Homebrew Cellar、UTM / OrbStack 应用包、现有 Docker 服务及本仓库。未全盘搜索，未读取个人磁盘或进入现有容器；“未发现”仅指上述范围。工具路径用 `~` 表示当前用户目录，不能将本机绝对路径写死到项目构建配置。

| 项目 | 版本 / 路径与证据 | 适用性与缺口 |
| --- | --- | --- |
| 宿主 | Darwin arm64；macOS 27.0.1，build 26A434 | x86_64 guest 按规划使用 TCG；未测 CPU / 内存性能 |
| Rust 1 | `1.96.0-aarch64-apple-darwin`；rustc `ac68faa20`，Cargo 1.96.0，LLVM 22.1.2 | 有 rustfmt、Clippy、rust-src；已装宿主、iOS、iOS simulator、Android ARM64 target，缺 `x86_64-unknown-none` |
| Rust 2 | `1.97.1-aarch64-apple-darwin`；rustc `8bab26f4f`，Cargo 1.97.1，LLVM 22.1.6 | 有 rustfmt、Clippy；只有宿主 target，缺 rust-src 和裸机 target |
| Rust nightly | `nightly-2026-10-13-aarch64-apple-darwin`；rustc / Cargo 1.101.0-nightly，LLVM 23.1.3 | 七项所需组件和裸机 target 已安装，安装后核验见第 2.9 节；T01 本地编译与链接已通过，见第 2.10 节 |
| 工具链选择 | 默认和 `RUSTUP_TOOLCHAIN` 仍选择 1.96.0；显式 `+nightly-2026-10-13` 查询正确进入 nightly | 三套工具链并存；项目命令及子进程必须选择指定 nightly，不能只依赖 rust-toolchain.toml |
| ELF 链接器 | 两套稳定版的 rust-lld 为 LLD 22.1.2 / 22.1.6；新 nightly 自带 LLD 23.1.3，GNU 模式版本查询通过 | nightly 链接器加载同一工具链的 libLLVM；T01 两种 profile 真实链接已通过，无须增加完整 LLVM 安装 |
| 本机 C 工具链 | Apple clang 21.0.0，默认 target `arm64-apple-darwin27.0.0` | 默认宿主配置不能视为 x86_64 裸机 C 工具链 |
| 独立 QEMU CLI | `/opt/homebrew/bin/qemu-system-x86_64`、`qemu-img` 均为 11.1.2，原生 arm64；版本 / 能力枚举与动态链接核验通过 | 工具核验见第 2.8 节；T02 已建立真实 guest 串口入口，验证见第 2.11 节 |
| UTM | `/Applications/UTM.app` 4.7.5；内置 QEMU 与 qemu-img 动态库含 10.0.2 版本字符串 | `file` 确认是 Mach-O shared library，并非可直接运行的 CLI；版本来自静态字符串，未执行 guest |
| UTM 固件 | `Contents/Resources/qemu/edk2-x86_64-code.fd` 与 `edk2-i386-vars.fd` | 配对 JSON 声明 x86_64、pc-q35-*；没有启动证据，不能把 ARM 固件代入 |
| Linux 服务 | OrbStack 2.2.4；Docker context 为 orbstack，CLI / server 均为 29.8.2，服务为 linux / aarch64 | 初次盘点只读 API 成功；已完成固定 Debian 的 apt / sqv 验证，并构建本地工具镜像；五包仅装在派生镜像，任务容器均已清理 |
| 镜像 / 引导工具 | PATH 未发现 sgdisk、gdisk、mkfs.fat、fsck.fat、mformat、mcopy、mdir、xorriso、limine | 宿主搜索不是全机不存在的断言；基础镜像未含五包；派生工具镜像已安装五个精确版本并通过 7 个 CLI 命令，见第 2.6 节；Limine 12.9.4 资产已按第 2.11 节引入 |
| 系统辅助工具 | hdiutil、diskutil、newfs_msdos、fsck_msdos、file、shasum 存在 | 不用这些存在性证据替代规划中的固定 Linux GPT/FAT 工具环境 |

Rust 可执行文件位于 `~/.rustup/toolchains/<toolchain>/bin/`；本轮直接调用已安装二进制及 rustup 的 installed 查询，未执行工具链安装或更新。官方说明 `x86_64-unknown-none` 有预编译组件，支持 no_std，使用 alloc 需提供 allocator；目标本身不强制 nightly。项目仍沿用固定日期 nightly 方向，具体依赖功能通过实际编译确认。[Rust target 说明](https://doc.rust-lang.org/rustc/platform-support/x86_64-unknown-none.html)

UTM 的固件 JSON 保留上游构建机路径，不能原样复用。以下 SHA-256 是本机文件实测，仅用于识别此次盘点样本，不代表项目选择了这些固件：

| UTM 文件 | 字节数 | SHA-256 |
| --- | --- | --- |
| edk2-x86_64-code.fd | 3653632 | `d23e35c96cbf47468e5c7c2ce82cfa0c825d4e916bb6bacbf3d8d81556350fe3` |
| edk2-i386-vars.fd | 328704 | `a5c722949ba13c60b08c1ad3507ef751424941781f66d529f5f1feded8320ccb` |

## 2. 精确候选与已验证工具环境

以下记录候选与实际验证范围：Debian 工具镜像已完成第 2.6 节的安装 / 可运行性核验，QEMU 已由用户按正常 Homebrew 方案安装并完成第 2.8 节核验，指定 Rust nightly 已安装并完成第 2.9 节工具核验；它们都不是已冻结的产品依赖。版本号、包修订和架构一并核对；安装时如果来源内容变化、指定版本不可用或校验不符，应报告差异并调整方案，不能自动切换 latest。Rust / Debian 元数据于 2026-10-14 核对；正常 Homebrew QEMU 候选于 2026-10-19 重新核对并执行 dry-run。

| 层次 | 精确候选 | 来源与核对结果 |
| --- | --- | --- |
| Rust | `nightly-2026-10-13-aarch64-apple-darwin`，rustc `1.101.0-nightly (e9bbadf68 2026-10-12)` | 官方日期 manifest 已读取；安装后七项组件身份相符，rustc 实际版本与候选一致；T01 本地项目编译证据见第 2.10 节 |
| Rust 安装集 | minimal profile + rust-src、rustfmt、clippy；target 为 `x86_64-unknown-none` | 已安装宿主及裸机两个 target，使用自带 rust-lld；本次安装集不包含额外 llvm-tools、GDB 或交叉 GCC |
| QEMU | Homebrew `qemu 11.1.2`，formula revision 0、bottle rebuild 0，`arm64_golden_gate` | 官方 formula API 提供匹配 macOS 27 ARM64 的 bottle；已装版本与收据匹配，来源身份及哈希见下表及第 2.8 节 |
| x86_64 UEFI | 上述 QEMU 11.1.2 包内的 `edk2-x86_64-code.fd` + `edk2-i386-vars.fd` | QEMU 对应 tag 的 README 标明固件源为 `edk2-stable202302`；已按安装包文件、descriptor 与实测哈希核对，见第 2.8 节；第 2.11 节已取得启动证据，不借用 UTM 文件 |
| Linux 基础环境 | `debian:trixie-20261005-slim`，`linux/arm64/v8` | registry index → ARM64 manifest 映射与响应哈希已核对，见第 2.1 节；已按该 digest 拉取并执行第 2.5 节验证 |
| GPT | Debian trixie ARM64 `gdisk=1.0.10-2+b1` | 提供 sgdisk；不能误用该包 amd64 的 `1.0.10-2` 修订 |
| FAT 格式 / 检查 | Debian trixie ARM64 `dosfstools=4.2-1.2` | 提供 mkfs.fat、fsck.fat |
| FAT 文件访问 | Debian trixie ARM64 `mtools=4.0.48-1` | 提供 mcopy、mdir 等，可操作普通镜像文件 |

Rust manifest：[固定日期清单](https://static.rust-lang.org/dist/2026-10-13/channel-rust-nightly.toml)。安装前网页工具未能读取该资源，后经只读 HTTPS 文本请求成功解析；2026-10-19 重核清单与同源 SHA 一致。工具链后由用户安装，本轮不重新下载归档。

QEMU：[formula API](https://formulae.brew.sh/api/formula/qemu.json)、[formula 源码](https://github.com/Homebrew/homebrew-core/blob/master/Formula/q/qemu.rb)、[固定 release 的固件来源](https://github.com/qemu/qemu/blob/v11.1.2/pc-bios/README)、[x86_64 配对 descriptor](https://github.com/qemu/qemu/blob/v11.1.2/pc-bios/descriptors/60-edk2-x86_64.json)。仅用包版本不能推断固件已兼容；安装后文件哈希已记录于第 2.8 节，实际启动结果仍未取得。

Linux：[Official Images 标签声明](https://github.com/docker-library/official-images/blob/master/library/debian)、[ARM64 构建产物索引](https://github.com/debuerreotype/docker-debian-artifacts/blob/dist-arm64v8/trixie/slim/oci/index.json)、[gdisk](https://packages.debian.org/trixie/gdisk)、[dosfstools](https://packages.debian.org/trixie/dosfstools)、[mtools](https://packages.debian.org/trixie/mtools)。基础镜像标签不锁定后续 apt 软件源；正式工具镜像须同时记录软件源快照、完整 dpkg 清单和最终镜像 digest，不能仅靠这三项顶层版本宣称传递依赖已经锁定。

| 对象 | 元数据提供的 SHA-256 / digest |
| --- | --- |
| Rust 宿主完整发行归档（供识别，不表示 minimal 会下载整个归档） | `b3344b44dd3af7a6864c1156a07b40610cda3b6eaa9bbecb89cb7f91e9c3e2d3` |
| Rust 裸机 target 的 xz 归档 | `316173a4802efa9e6a87e37e9678019a66ef5da7b1e51d85b0e83f8bd74583d0` |
| QEMU 11.1.2 source tar.xz | `731b5681e4bb18be313231579b8efd0296c5b015fa36dc533874b639ba838016` |
| QEMU arm64_golden_gate bottle | `a399faaf2f8fb45d3b1f35704041a9104f7f717e9fda1b12d4deac9e919d0d33` |
| Debian ARM64 构建产物 manifest | `sha256:a2ca65377c251208de42e1a2722cb949211236c161b634f6f3663754e2d06850` |

表内 Rust 哈希来自官方文本元数据；工具链后由用户安装，本轮核对已装 manifest、CLI 与文件，不声称独立复验了原始发行归档。QEMU 后由用户安装，本轮只核对已装文件 / 收据 / SBOM，不声称重新下载并校验了原始 bottle 归档。Debian 日期标签映射已补齐，并已按下述 ARM64 digest 拉取与运行任务验证容器；具体运行证据见第 2.5 节，不把原先的元数据核对本身当成执行证明。

QEMU formula 原文现已取得并计算内容哈希，与 API 的 `df8fe626603a12e042c0b33141343a3c36f059990addff1be4db4479fabe3561` 一致；固定来源见第 2.3 节。普通 `brew install qemu` 会随 formula 变化，不能视为永久精确安装命令。

### 2.1 Debian registry 映射与工具包影响

通过 Docker Hub 的匿名 registry 读取日期标签 index，再按平台 descriptor 读取 ARM64 manifest；两份响应均重新计算 SHA-256，与 registry 标识 / descriptor 一致。映射核对时只读取 JSON 元数据；后续经明确授权拉取镜像层并运行验证，见第 2.5 节。

| 证据 | 精确值 |
| --- | --- |
| 标签 | `docker.io/library/debian:trixie-20261005-slim` |
| 多平台 index | `sha256:a29215f6a35e51e22adffa17f89e9d2ef06214e64a2bad10d765c46aea49f11f` |
| 选定平台 | `linux/arm64/v8` |
| 选定 manifest / 后续拉取身份 | `docker.io/library/debian@sha256:a2ca65377c251208de42e1a2722cb949211236c161b634f6f3663754e2d06850` |
| 上游构建来源 revision | `cf1f4a45447842b45e9952e0f018ae734a7341c7` |
| layer 元数据 | 30,200,282 字节；`sha256:bbeda6b4abb749f743f4547ef5a28070a14de8caef211daa5afb78d5b5fa21ba`；Docker 按固定 manifest 拉取完成 |

来源为 [registry 日期标签](https://registry-1.docker.io/v2/library/debian/manifests/trixie-20261005-slim)与 [ARM64 构建包清单](https://github.com/debuerreotype/docker-debian-artifacts/blob/cf1f4a45447842b45e9952e0f018ae734a7341c7/trixie/slim/rootfs.manifest)。registry 查询需要匿名 pull scope token，token 不写入文档或日志。

对照基础包清单与已验证的 `20261005T000000Z` trixie main ARM64 Packages 索引，按 `--no-install-recommends` 推导以下五包新增；基础 libc6、libgcc-s1、libstdc++6、libtinfo6、libuuid1 等已满足这些包的必需版本。此元数据推导先由第 2.5 节的实际 apt 模拟求解确认，再由第 2.6 节的独立工具镜像构建完成实际安装；原基础镜像没有被修改。构建的版本 / 架构 / 大小 / 包体哈希输入以 [packages.tsv](../../tools/debian-image/packages.tsv) 为准，下表为对应说明。

| 新增包 | 精确版本 | 包下载字节 | Installed-Size（KiB） | 包 SHA-256 |
| --- | --- | --- | --- | --- |
| gdisk | 1.0.10-2+b1 | 216476 | 1089 | `b6b48390e63bff9d18b32be3270910fab83f8c14117d49ada13cba8a2a75c7e9` |
| dosfstools | 4.2-1.2 | 130564 | 374 | `7ec5c86659561b5e1b412227e0e3fab9dc17e4214274cb1b4cb3b5c5f8c288e9` |
| mtools | 4.0.48-1 | 192396 | 504 | `296cf0a6b06433520effc30542a695307f4abf0d377f94d8a22dc8bd1dd4785f` |
| libncursesw6 | 6.5+20250216-2 | 124048 | 568 | `72121aeb08be2d915da321ddfae74f62a0764286f336279b2c2609ba07496d6d` |
| libpopt0 | 1.19+dfsg-2 | 42808 | 257 | `b58ba178effc24280c4c6be3cf2c93a34607e18ad76b2f74b2de818136699076` |

五包合计 706,292 字节下载、2,792 KiB 安装大小；不含基础镜像、包索引、缓存和容器存储开销。groff-base、libgpm2 属 recommends，floppyd 属 suggests，不纳入该安装集。五包在快照 main 索引中的版本、架构、大小和 SHA-256 均与上表一致；其快照 `.deb` 路径逐项 HEAD 返回 200，Content-Length 与表内一致。早期 HEAD 仅证明路径可用；第 2.6 节已实际下载全部五个 `.deb`，逐项核对字节数、SHA-256 和包身份后才安装。

#### 快照签名与索引证据

基础镜像默认使用移动的 trixie / trixie-updates / trixie-security 源。选择上游 [snapshot 源模板](https://github.com/debuerreotype/docker-debian-artifacts/blob/cf1f4a45447842b45e9952e0f018ae734a7341c7/trixie/slim/rootfs.debian-sources-snapshot)的 `20261005T000000Z`；main / updates 使用 `archive/debian`，security 使用 `archive/debian-security`。固定基础镜像 digest 不能代替此软件源冻结。

本机未发现 gpg / gpgv；没有为核验安装它们。临时核验程序按 OpenPGP v4 格式解析实际的 RSA 签名，用已有 Python cryptography 验证 RSA PKCS#1 v1.5；校验主钥指纹、签名子钥绑定、子钥交叉认证与子钥到期时间，再验证三个 InRelease 的规范化正文。另用已有 OpenSSL 3.6.4 的 `dgst -sha256 -verify` 对提取的三个签名独立调用复核，均返回 `Verified OK`。正文改动和签名位翻转的负向样本均被拒绝。未执行下载的 formula 或安装脚本。

信任锚来自 Debian 官方 HTTPS 公钥文件，主钥 / 子钥指纹同时对照 [FTP master 公钥页](https://ftp-master.debian.org/keys.html)和 [2025 年公钥公告](https://lists.debian.org/debian-devel-announce/2025/04/msg00001.html)。这项早期证据是固定签名的密码学复核，**本身不等于 apt / sqv 的策略验证**，也没有建立离线预置信任锚或核验所有并列签名。后续已在固定镜像内使用 debian-archive-keyring 2025.1、apt 3.0.3、sqv 1.3.0-3+b2 完成实际验证，见第 2.5 节；早期临时解析程序没有进入 APT 信任路径。

| 公钥用途 | 主钥指纹 | 已验证签名子钥指纹 | 公钥文件 SHA-256 |
| --- | --- | --- | --- |
| trixie / updates | `04B54C3CDCA79751B16BC6B5225629DF75B188BD` | `B8E5F13176D2A7A75220028078DBA3BC47EF2265` | [archive-key-13.asc](https://ftp-master.debian.org/keys/archive-key-13.asc)：`6f1d277429dd7ffedcc6f8688a7ad9a458859b1139ffa026d1eeaadcbffb0da7` |
| trixie-security | `5E04A1E3223A19A20706E20F9904613D4CCE68C6` | `89C87ACEA5DD6B8E6A7068808E9F831205B4BA95` | [archive-key-13-security.asc](https://ftp-master.debian.org/keys/archive-key-13-security.asc)：`844c07d242db37f283afab9d5531270a0550841e90f9f1a9c3bd599722b808b7` |

两个子钥的绑定签名分别声明到期于 2035-03-28 12:50:29 / 12:51:41 UTC；所读公钥文件未含主钥或子钥撤销签名。每个 InRelease 只需此处相应的一个已核验 Debian 13 签名建立本次证据，其他并列签名不记作通过。

| 快照 suite / InRelease 来源 | InRelease 字节 / SHA-256 | main/binary-arm64/Packages.xz 字节 / SHA-256 |
| --- | --- | --- |
| [trixie](https://snapshot.debian.org/archive/debian/20261005T000000Z/dists/trixie/InRelease) | 140421 / `0584fba32e13e0ab8285fb16c27adea1ec03a73669c18702821094fd6ca86675` | 9614192 / `be16b37b2f740f066ea93d35d56f04f94d63693e5a3eb421b052bf86fae75bcd` |
| [trixie-updates](https://snapshot.debian.org/archive/debian/20261005T000000Z/dists/trixie-updates/InRelease) | 47340 / `ef1bab53128b164c03c968625d0f2e8841e3e754ff358ab010ccc2c7dbf6124a` | 4424 / `fe771d58d4af39dbb94142d6f3ce578d340c6b1364c172d9e87f2287bdc4994b` |
| [trixie-security](https://snapshot.debian.org/archive/debian-security/20261005T000000Z/dists/trixie-security/InRelease) | 43409 / `1a25f10a8e266ba293823ac2c52325b7333e49dddbc2ef74de71f8d7c6d6b7f8` | 264940 / `0a6cb15941f175daed3a39cb59228207d856749ab866e591b7e02e9bce8e1726` |

三个压缩索引均按已签名 Release 的 SHA256 段校验字节数和哈希；解压后的 Packages 也分别匹配 Release 声明的 `f97011263173eaccb1a215a28a6ec7ba1f6e5cebd8bb68e8fa0475b1d4021161`、`860a644dcb3ccd96a058f6c7717488f3d88ed42b0a53a6eac3ced6adf88e853b`、`7366882e60e70662a059c63b836d30ac140560de046080c2ae6dfeff1deae4fd`。main 索引与前轮当前源恰好相同，但本轮证据已来自固定快照及其签名，不再依赖移动源内容不变的假设。

trixie Release 的 Date 为 2026-09-12 07:55:41 UTC，没有 Valid-Until；updates / security 的 Date 分别为 2026-10-04 20:10:33 / 22:05:35 UTC，Valid-Until 分别为 2026-10-11 的同一时刻，核对当日已过期。签名正确不代表有效期检查通过。后续历史重现须仅对这组固定 snapshot 源设置 `Check-Valid-Until: no`，保留明确的 Signed-By、签名与包哈希校验；不全局禁用检查，不使用 trusted=yes / AllowInsecureRepositories，也不静默切回移动源。[snapshot 使用说明](https://snapshot.debian.org/#usage)、[APT 源配置](https://manpages.debian.org/trixie/apt/sources.list.5.en.html)

五个新增包没有声明 Pre-Depends、Conflicts 或 Breaks；必需 Depends 逐项检查后，已有 libc6 2.41-12+deb13u4、libgcc-s1 / libstdc++6 / gcc-14-base 14.2.0-19、libtinfo6 6.5+20250216-2、libuuid1 2.41.5-0+deb13u1 满足版本限制，包括 libncursesw6 对 libtinfo6 的精确等号要求。新增包所需的这些基础依赖递归仍由既有基础集合满足。updates 没有这五包，security 也未提供它们的其他候选；元数据结论为新增五包、无需因这五包升级基础库；第 2.5 节的实际 apt 模拟事务已得到同样结果。

固定基础包清单 SHA-256 为 `d36f1afce31468d16ff66da178751c73bfd5347271f8411015f8b937cd3b1132`。其中没有 ca-certificates，不能把宿主 HTTPS 查询成功推成容器 HTTPS 已可用；实际构建须遵循已审阅源模板的传输方式与签名校验，若改用需要新增 CA 包的方式，应重新记录依赖影响。新增包须纳入安装清单与授权范围。

### 2.2 正常 Homebrew QEMU 安装基线与预演

2026-10-19 按用户要求改用现有 `/opt/homebrew/bin/brew` 与官方 `homebrew/core`，安装到共享 `/opt/homebrew`。不再实施专用 `/opt/rrt01`、固定 tap 或第二套 Homebrew / portable Ruby；此前方案仅保留在月度日志与 Git 历史。本次安装基线为 **11.1.2（revision 0、bottle rebuild 0）**，运行依赖跟随本次官方 formula 解析，包含 **libssh 0.12.2_1 → openssl@4 4.0.3**。这不是原 OpenSSL 3 固定集合，也不是永久冻结的安装锁。

先核对本机 Homebrew 提交 `b3625f73d3e3574c5789ee32eb7b06627b788ec4`、所需目录和已有 portable Ruby 4.0.6_2，再实际执行 `/opt/homebrew/bin/brew install --formula --dry-run --no-ask qemu`，退出 0。命令级设置 `HOMEBREW_NO_AUTO_UPDATE=1`、`HOMEBREW_NO_ANALYTICS=1`、`HOMEBREW_NO_INSTALL_CLEANUP=1`，缓存 / 日志 / 临时目录放在本任务忽略目录；保留官方 API 解析及既有依赖检查，不改 HOME 或全局配置。预演下载了 API / bottle manifest 文本元数据，没有下载软件归档或执行安装。

实际计划为 **QEMU 本体 + 22 项新增依赖、4 项依赖升级、3 项既有依赖复用**，共 30 项。30 份官方 API 与本机 `brew info --json=v2` 的版本、依赖及目标 bottle 身份一致，运行图为 30 节点 / 39 条引用。下表记录安装前状态与预演；安装后的 30 项活动版本均与候选相符，实测见第 2.8 节。“复用”不表示既有 keg 与当前 bottle 字节相同或已通过全部功能兼容验证。

| 包 | 安装前 → 候选版本（含 formula revision） | 预演动作 | bottle rebuild / SHA-256 |
| --- | --- | --- | --- |
| ca-certificates | 2026-08-13 → 2026-09-25 | 升级 | 0 / `81804ad8a70a7a8d2a0a964d106765ff88716b310decaeffb4b4895a3252186a` |
| capstone | 未安装 → 5.0.9 | 新增 | 0 / `6b31fe379681e2c0778e30b3516cdfc2cfdff6424f666463643f1507039daf0b` |
| dtc | 未安装 → 1.8.1 | 新增 | 0 / `92ee4960b1643f3ba722d3d0cd9eb31af546215c7eaf858e76e2c69dd2c7afe8` |
| gettext | 1.0 → 1.0 | 复用 | 2 / `4db034aa2ae4b1f18d86906707ece14c895198090ad028d2fb1ae4fbeb3ca6fd` |
| glib | 未安装 → 2.90.1 | 新增 | 1 / `5ccb7a549258ed35cddc280882a11a854bd0ef1b2329a1ce77e43e39d2d98e3a` |
| gmp | 未安装 → 6.3.0 | 新增 | 1 / `5116a8201d8e044aef7d486da7e57f1e4dd2d8554ea6b540b44e45c0804f8f6f` |
| gnutls | 未安装 → 3.8.13_2 | 新增 | 1 / `366c9b9c0a6b246af58952c4bb5ac921ec5be87bdc23c0b9d8b2ca97b1a3d996` |
| jpeg-turbo | 未安装 → 3.2.0 | 新增 | 1 / `7bc0f7c007a73c68da8c11055e836de66c2814c1b0ca0302da9a6317199fd37a` |
| json-c | 未安装 → 0.19 | 新增 | 1 / `6b45746f31780a84ae3ed11d056bd101d1b0a6d0f16bf91aad2d35a18f6107dc` |
| libidn2 | 未安装 → 2.3.8 | 新增 | 0 / `bacc89595e4e8d2a4e14eb71730ae96a1ca68830068a741c59fc363a355ef1bc` |
| libpng | 未安装 → 1.6.59 | 新增 | 0 / `7e04225ac0bc048d2b12c603f678e5fa36459909812f2f1306dbd97af337cdec` |
| libslirp | 未安装 → 4.9.5 | 新增 | 0 / `9c0233380116a46e7d292a7f0b1b3084214f399ae839806bcff0018f581da405` |
| libssh | 未安装 → 0.12.2_1 | 新增 | 0 / `48110039ef444f383b5fab938dffbca01203784eafcf2a05135477cffef15751` |
| libtasn1 | 未安装 → 4.21.0 | 新增 | 0 / `68d1748171848565af7a083ca92b834ab1fe4ac7832140b1cd22fd1fcb072fd7` |
| libunistring | 1.4.2 → 1.5 | 升级 | 0 / `fec6be46cabaefd1dc5d5ecd029c50aeaef6c93d9c7de4425968047811575e81` |
| libusb | 未安装 → 1.0.30 | 新增 | 0 / `b462926c2314b5bb7d1a6721f9a3cf7336a4166ba67024b4bbd0226de457132a` |
| libyaml | 0.2.5 → 0.2.5 | 复用 | 0 / `afaaa073d70a7e69f0ff53dcdf1ee08d1ac594eb2e458afa665403adf4209078` |
| lz4 | 未安装 → 1.10.0 | 新增 | 3 / `53ea7532077fe43abfe3d6e0d9991ebc8370e9edcc508f997c92902d60c8b151` |
| lzo | 未安装 → 2.10 | 新增 | 0 / `928ed0070e25fe8082e24daa3f967657be0c1c5c72c14a3ac4cd498874eeec11` |
| ncurses | 未安装 → 6.6 | 新增 | 0 / `36a1f053f1be8ce8dce8a92b68395fb1483b077d313077e9c8f4b20b6f712602` |
| nettle | 未安装 → 4.0 | 新增 | 0 / `42ff85a054b4a265542175dd31f4a515e0a3e7d8113cfddacc5472555a036bc8` |
| openssl@4 | 未安装 → 4.0.3 | 新增 | 0 / `cfe1f3ee8ddafdb7f19fe4d4dd600e2b84257df4fa09a169ccb7322d38483f90` |
| p11-kit | 未安装 → 0.26.5 | 新增 | 1 / `a7c4679040141c7c8cb0861e164126871f7e0eb485df6da5ebecc3665e185ce2` |
| pcre2 | 10.47_1 → 10.49 | 升级 | 0 / `5cac44323243138490ca74a2499fd347fa836df6b5fffa789944be12110e91ff` |
| pixman | 未安装 → 0.46.4 | 新增 | 1 / `918ff532bf70bc121376f4b51420f44fc1abd0b9c519d7f8040f6ad9d304bc02` |
| qemu | 未安装 → 11.1.2 | 新增 | 0 / `a399faaf2f8fb45d3b1f35704041a9104f7f717e9fda1b12d4deac9e919d0d33` |
| snappy | 1.2.2 → 1.3.1 | 升级 | 0 / `7f20ac629eaf9a34a0e4d0e1fe60a933d42ececf3d956988fa8b24916e467c85` |
| vde | 未安装 → 2.3.3 | 新增 | 0 / `972ce0f14fb0fe92932f45b887019b228ac4529f06d0a95eeb88ece1359d76ba` |
| xz | 5.8.4 → 5.8.4 | 复用 | 0 / `b2b5d6523153be05c20bcc51cd358ea3dd1f4bf893748fdedb779ab508ea63ce` |
| zstd | 未安装 → 1.5.7_1 | 新增 | 0 / `7fb4af03304cc4897326168cdcd53290311c5543150f5502a61c3e84b6d62765` |

除 ca-certificates 使用 `all` 外，目标平台均为 `arm64_golden_gate`。复用三项的 bottle 哈希仅识别当前候选，运行身份以已有收据与安装后实际链接为准。ca-certificates 还保留旧 keg 2026-05-14，安装前 opt 指向 2026-08-13，安装后为 2026-09-25；旧 keg 保留，见第 2.8 节。当前集合没有安排升级 / 移除 openssl@3，也没有 pin 阻止上述四项升级。

普通 Homebrew 会随上游和本机状态变化；执行前须重新预演并比较本表。`HOMEBREW_NO_AUTO_UPDATE` 只控制命令自动更新行为，不构成依赖锁。预演不验证真实 pour、链接、post-install 或所有反向依赖；实际安装发现损坏链接时仍可能触发相关依赖升级 / 重装，不能屏蔽检查来强行维持 23 / 4 / 3。出现额外动作、版本 / 哈希变化或源码构建需求时，先列明差异并更新影响范围。[Homebrew install / dry-run 说明](https://docs.brew.sh/Manpage#install-options-formulacask-)

### 2.3 共享依赖与其他项目影响

本轮保存的官方 API 指向 homebrew-core 提交 `d929e58761d4e047dbb728b514fae89f9eef1cf1`。另读取以下七份固定提交原文，重新计算内容 SHA-256 与 API 对照；没有执行配方或 post-install。其余候选的来源路径 / commit / SHA 保存在本地 API 证据中。

| 官方配方原文 | SHA-256 |
| --- | --- |
| [qemu](https://github.com/Homebrew/homebrew-core/blob/d929e58761d4e047dbb728b514fae89f9eef1cf1/Formula/q/qemu.rb) | `df8fe626603a12e042c0b33141343a3c36f059990addff1be4db4479fabe3561` |
| [libssh](https://github.com/Homebrew/homebrew-core/blob/d929e58761d4e047dbb728b514fae89f9eef1cf1/Formula/lib/libssh.rb) | `77d11f59dc8fbf677e0be68be9a7711f1433e5d238ea02a3e4bbc759392ee8ba` |
| [openssl@4](https://github.com/Homebrew/homebrew-core/blob/d929e58761d4e047dbb728b514fae89f9eef1cf1/Formula/o/openssl@4.rb) | `9e6998cc58157aa31b16144b11b67d686caccd3032d7882a76eccb53ce0730f7` |
| [libunistring](https://github.com/Homebrew/homebrew-core/blob/d929e58761d4e047dbb728b514fae89f9eef1cf1/Formula/lib/libunistring.rb) | `e19b8847465634aa2ab365c7fa641216450ad26cc02bddfce08c8d17342d21dc` |
| [pcre2](https://github.com/Homebrew/homebrew-core/blob/d929e58761d4e047dbb728b514fae89f9eef1cf1/Formula/p/pcre2.rb) | `2dcb74b4bc19dc81ace51feac7bb626b679c7b730eca1d3492d73fe822134fb8` |
| [ca-certificates](https://github.com/Homebrew/homebrew-core/blob/d929e58761d4e047dbb728b514fae89f9eef1cf1/Formula/c/ca-certificates.rb) | `e7807634f02d41cfad036cdebb546daacd45e118fcb463acc6c6e4f6e07dcf3f` |
| [snappy](https://github.com/Homebrew/homebrew-core/blob/d929e58761d4e047dbb728b514fae89f9eef1cf1/Formula/s/snappy.rb) | `65ad62d494f32ebad469606114480e5aeb6e88cac51d6bd5067e7cfed4c86959` |

**OpenSSL 4 的影响不止新增一个并存目录。** 当前 formula 不是 keg-only，明确允许覆盖共享 `bin/openssl`、OpenSSL 头文件、`libssl*` / `libcrypto*`、pkg-config 与 CMake 的 OpenSSL 发现入口。安装前 `bin/openssl`、`include/openssl`、`lib/libssl.dylib`、`lib/libcrypto.dylib` 和 `lib/pkgconfig/openssl.pc` 均指向 openssl@3 3.6.4；安装后已核对默认 CLI 与这些共享入口转向 OpenSSL 4.0.3。`/opt/homebrew/opt/openssl@3` 及其版本化 dylib 可以保留，但不能据此声称共享默认不变或所有项目无影响。

| 变化 | 已观察到的使用路径 | 实际影响与后续验证 |
| --- | --- | --- |
| libunistring 1.4.2 → 1.5 | gettext 1.0 的收据与辅助 dylib 指向它；Git 收据间接包含 gettext | gettext 相关功能需验证；不能仅由收据推断每个 Git 命令必经该库 |
| pcre2 10.47_1 → 10.49 | Git 2.54.0、ripgrep 15.2.0 的实际 Mach-O 直接链接共享 opt/pcre2 | 两工具会加载升级库；需用合成仓库 / 文本检查相关正则功能 |
| snappy 1.2.2 → 1.3.1 | leveldb 1.23_2 直接链接；librime 1.17.0 经 leveldb 使用 | RadishLex 使用共享 librime 的本机开发 / 重新打包路径受影响；需合成数据的原生库功能验证 |
| ca-certificates 2026-08-13 → 2026-09-25 | OpenSSL 3、Ruby、CocoaPods、FFmpeg 的收据依赖链；OpenSSL 3 的 cert.pem 指向共享 CA 文件 | post-install 重建 `/opt/homebrew/etc/ca-certificates/cert.pem`，可能改变现有 TLS 信任结果；保留 OpenSSL 3 不隔离此影响 |
| 新增 openssl@4 4.0.3 | 共享 CLI / 编译入口；RadishLex 脚本调用未限定路径的 `openssl cms` | 默认命令行为、算法 / provider 和构建发现需单独核对；未实测不能承诺兼容 |
| 新增 glib / gnutls / openssl@4 | API 声明 post_install_steps | glib 创建 `lib/gio/modules`，gnutls / OpenSSL 4 建立各自 etc 下的 CA 链接；均会写共享 prefix；本轮只核对安装结果，不重跑 post-install |

ca-certificates 的 macOS post-install 会读取 `/Library/Keychains/System.keychain` 与 `/System/Library/Keychains/SystemRootCertificates.keychain` 中的证书，结合 Mozilla CA 生成上述 bundle；源码不读取登录钥匙串或私钥。安装前只审阅源码；安装后仅核对 bundle 的存在、大小、摘要及引用链接，未执行 `security` 或摘录证书内容，也未观测用户安装期间的 post-install 过程。不能以 bottle 哈希保证最终信任集合相同；升级后的 TLS 行为仍未验证。

其他项目核对限于相关源码和已安装二进制的 `otool -L`，未修改或运行兄弟项目：RadishLex 的 `crates/ime-engine-rime/build.rs` 使用 `RIME_INCLUDE_DIR` / `RIME_LIB_DIR` 或 pkg-config 的 rime；`scripts/check-macos-upgrade-product-coordination.sh` 会取 `brew --prefix librime`；`scripts/build-manager-macos-dpk-qualified-product.sh` 使用未限定路径的 `openssl cms -verify`。其 `scripts/macos-imk/bundle_dylibs.py` 会复制动态库并改写包内引用，因此不能推断已打包应用会自动加载升级后的共享库；具体制品仍需独立核对。

FFmpeg 的已安装二进制明确指向 `opt/openssl@3` 的版本化 dylib，不会仅因默认 `openssl` 切换就自动改用 ABI 4；但共享 CA 更新仍需考虑。其他项目通过 Git、ripgrep 或共享 TLS 间接受影响的范围取决于实际调用路径。本次不是所有项目的完整兼容性审计，也没有取得升级后的功能证据。

### 2.4 正常 Homebrew 安装与失败处理方案

以下保留正常安装 / 后续重装的操作边界。用户已完成本次安装并选择默认使用 OpenSSL 4；本轮仅做第 2.8 节安装后核验。需要 OpenSSL 3 的项目在各自命令或构建入口明确指定其专用路径，不全局切回，也不以 PATH 设置替代编译库路径选择。

1. **复核实际范围。** 在现有 `/opt/homebrew` 重做版本 / 来源核对和 dry-run，确认本表的候选及新增 / 升级动作。若默认 OpenSSL 入口必须保持 3，则当前正常安装方案不满足该约束，应先调整方案；不临时加入强制链接、自定义 tap 或依赖跳过。
2. **保存安装前状态。** 记录全部已装收据、相关 opt / linked-keg / bin / lib / 头文件及构建发现链接、受影响工具版本；在安装授权范围内保留受影响旧 keg、配置和 CA bundle 的可恢复副本，私密材料不进入仓库或日志。仅设置本次命令不清理旧版本；不运行全局 upgrade / cleanup / autoremove，不把保留旧 keg 当作完整回滚。
3. **按正常依赖安装。** 使用现有 `/opt/homebrew/bin/brew install --formula qemu`，命令级保留第 2.2 节的自动更新 / 清理控制及官方依赖检查。只接受已审阅的 bottle；若需要源码构建、额外包、移除既有包或修改全局设置，停止并报告范围变化。正常安装会写共享 Cellar、opt、bin、lib、include、share 和 etc，并可能调整反向依赖；不可按专用环境的“共享零变化”验收。
4. **核对实际结果。** 逐项比较收据 / 链接差异、真实版本及库来源，记录 OpenSSL 3 / 4、默认 CLI 与编译发现、CA bundle 的结果；验证 Git / ripgrep 及相关原生库的代表性合成用例。兄弟项目运行或修改按对应项目授权处理。本项目完成第 4 节的 QEMU CLI、TCG、机器型号和固件检查后，才取得工具可运行证据；guest 启动仍属后续验证。
5. **失败保留现场。** 保存失败阶段、日志、已完成动作与共享状态差异，停止继续安装 / 清理。卸载 qemu 不会撤销四项升级、默认 OpenSSL 链接或 CA 更新；Homebrew 安装不是完整事务。恢复须逐项核对当前使用者与前置备份，形成针对实际失败的恢复操作，不直接回写旧收据、删除共享库或批量重链。没有演练过的恢复路径不声明可靠。

本方案复用用户日常 Homebrew，后续升级由其正常维护流程管理。RadishRoot 在每次验收中记录实际 QEMU、依赖、固件与机器配置身份；共享升级后重跑受影响验证，不能长期沿用旧运行证据，也不自动引入项目私有冻结环境。

### 2.5 Debian apt / sqv 验证方法与实测

以下方法独立于宿主 QEMU 安装。已于 2026-10-14 在用户明确授权的固定 digest 临时容器内完成，实测结果见本节末尾；只验证签名、历史快照有效期与模拟求解，不安装五个工具包。重现时仍需覆盖镜像拉取和容器执行的授权。

1. 仅拉取第 2.1 节 ARM64 manifest digest，记录实际平台、image ID 与容器 ID。使用任务专用临时容器和 `/work` 写入区，不使用 privileged、宿主设备、Docker socket 或其他项目卷；宿主只提供只读公开核验材料。核对镜像内 apt 3.0.3、sqv 1.3.0-3+b2、debian-archive-keyring 2025.1 和完整 dpkg 清单；保存 `/var/lib/dpkg/status` 哈希。版本或基础清单不符即停止。
2. **离线 sqv。** 在 network=none 的容器内先读 `sqv --help`，使用镜像自带的 `/usr/share/keyrings/debian-archive-trixie-automatic.gpg` 验 trixie / updates，使用 `debian-archive-trixie-security-automatic.gpg` 验 security。命令形式为 `sqv --cleartext --signatures=1 --keyring=<对应 keyring> --output=<新的 Release 输出> <InRelease>`。记录 UTC 时间、keyring 哈希、工具版本、退出码及签名者；使用默认当前策略，不回拨时间、不放宽证书策略。三个都成功后，按输出 Release 重新校验压缩与解压索引。另用独立副本测试正文篡改和错误 keyring，必须失败；不能覆盖原证据。[sqv 1.3 手册](https://manpages.debian.org/trixie/sqv/sqv.1.en.html)、[keyring 包文件清单](https://packages.debian.org/trixie/all/debian-archive-keyring/filelist)
3. **隔离 APT。** 新的网络阶段容器继续使用相同 digest；APT_CONFIG 指向 `/work/apt.conf`。将 `Dir::Etc::parts` 指向已创建的任务空配置目录、`main` 指向空配置文件，以隔离镜像额外配置 / hooks；sourcelist 指向 `/work/snapshot.sources`、sourceparts 指向任务空源目录，lists 为全新 `/work/lists`，archives 为 `/work/archives`，status 仍读 `/var/lib/dpkg/status`，pkgcache / srcpkgcache 为空。目录为 `_apt` 提供必要权限，不用关闭下载沙盒补救。用 apt-config dump 核对最终设置，不继承代理凭据或策略覆盖；记录输出时不包含秘密。不要把 parts 设为 `-`：APT 3.0.3 会尝试读取 `/etc/apt/-/` 并产生目录缺失警告。不同重跑使用新的任务子目录，不复用旧 lists。

源文件仅包含以下两个 deb822 stanza；HTTP 沿用已审阅 snapshot 模板，避免为基础镜像缺 CA 而新增包，真实性继续由 Signed-By 和索引 / 包哈希保证。`Check-Valid-Until: no` 只处理这组历史快照的已知过期；保留 Check-Date 和签名检查，不设置 Trusted 或允许不安全仓库。

```text
Types: deb
URIs: http://snapshot.debian.org/archive/debian/20261005T000000Z/
Suites: trixie trixie-updates
Components: main
Architectures: arm64
Signed-By: /usr/share/keyrings/debian-archive-trixie-automatic.gpg
Check-Valid-Until: no

Types: deb
URIs: http://snapshot.debian.org/archive/debian-security/20261005T000000Z/
Suites: trixie-security
Components: main
Architectures: arm64
Signed-By: /usr/share/keyrings/debian-archive-trixie-security-automatic.gpg
Check-Valid-Until: no
```

4. **实际 APT 更新与策略。** 执行 `apt-get -o APT::Update::Error-Mode=any -o Debug::Acquire::sqv=true -o Debug::pkgAcquire::Auth=true update`，要求退出 0，记录实际 sqv 验证链；需要方法协议细节时额外启用 `Debug::pkgAcquire::Worker=true`。本版本的 gpgv 调试开关不产生所需的 sqv 调用日志；不能出现未认证源、NO_PUBKEY 或下载失败后沿用旧索引。按第 2.1 节比对收到的三个 InRelease；若 APT 另存 lz4 等格式，用镜像自带 apt-helper cat-file 解码，再核对已认证的 Packages 哈希。另开全新 lists 目录，移除源内 Check-Valid-Until 例外，确认 updates / security 因过期而失败；不将该负向结果用于后续求解。[apt-get 手册](https://manpages.debian.org/trixie/apt/apt-get.8.en.html)、[APT 配置顺序](https://manpages.debian.org/trixie/apt/apt.conf.5.en.html)
5. **只模拟求解。** 先用 apt-cache policy 核对五包的版本与快照来源，再在成功更新的配置下执行下列命令。必须得到 0 upgraded、5 newly installed、0 removed，Inst 恰好是表内五个精确版本，不能有基础包升级或额外 recommends。输出即使退出 0，集合不符也判失败。

```sh
apt-get --simulate --no-install-recommends --no-remove install \
  gdisk=1.0.10-2+b1 dosfstools=4.2-1.2 mtools=4.0.48-1 \
  libncursesw6=6.5+20250216-2 libpopt0=1.19+dfsg-2
```

6. **收尾。** 再次核对 dpkg status 哈希和包清单未变、archives 内无下载的 deb，保存命令、退出码和必要公开输出；退出并移除本任务容器及专用临时数据，保留证据时记录位置。只删除归属明确的镜像 / 缓存，不做全局 prune。失败时修正明确原因后重跑对应步骤，不关闭签名、改用移动源或实际安装来“试出”答案。只有这套实际流程通过才能记录 apt / sqv 验证；工具包安装与制镜像另按授权执行。

#### 2026-10-14 实测结果

验证使用固定 manifest `sha256:a2ca65377c251208de42e1a2722cb949211236c161b634f6f3663754e2d06850`；Docker inspect 返回 image ID 同值、`linux/arm64`，逻辑 Size 为 138,708,925 字节。初始本地不存在此镜像，本轮拉取成功。容器内 78 项完整包清单逐字匹配第 2.1 节的固定基础清单；用 `dpkg-query` 的 `${binary:Package}` 保留多架构后缀，不能用缺少后缀的 `${Package}` 误报版本差异。

| 检查 | 实际结果 | 证据边界 |
| --- | --- | --- |
| 组件身份 | apt 3.0.3；sqv 包 1.3.0-3+b2，程序 1.3.0 / sequoia-openpgp 2.0.0 / Nettle 3.10；keyring 2025.1 | 使用基础镜像自带组件，没有另装验证器 |
| 离线签名 | network=none；main / updates / security 的 sqv 均退出 0 | main / updates 输出 Debian 13 自动签名主钥指纹，security 输出对应安全主钥；均与第 2.1 节一致 |
| 签名负向 | 三份正文篡改、三次错误 keyring，共六项均退出 1 | 保留原始证据，负向副本未用于 APT 更新 |
| 索引链 | sqv 输出的 Release 验证三个压缩 / 解压 Packages 的大小与 SHA；APT 收到的三个 InRelease 与解码 Packages 再逐字匹配既有证据 | 未下载 .deb；不声明包体哈希实测通过 |
| APT 源策略 | 全新隔离 lists 的 update 退出 0，无 W:/E:、NO_PUBKEY 或下载沙盒降级；调用日志显示 `/usr/bin/sqv`，三次退出 0、三次 Signature verification succeeded | Signed-By 仅相应 Debian 13 keyring；保持不安全源禁止与日期检查 |
| 有效期负向 | 新 lists、仅 updates / security，去掉源内有效期例外后 update 退出 100；两源分别报 Release expired | 证明历史快照例外有必要；没有关闭签名或全局日期检查 |
| 五包求解 | `0 upgraded, 5 newly installed, 0 to remove and 0 not upgraded`；Inst 恰为第 2.1 节五包及精确版本 | apt-cache policy 均为未安装、候选来自固定 trixie/main；groff-base / libgpm2 未进入事务 |
| 无安装与清理 | 前后完整包清单相同，dpkg status SHA 相同，archives 无 .deb；两个任务容器最终退出 0 后删除，标签查询无残留 | 镜像缓存保留，无容器或后台验证进程；没有制镜像、QEMU 安装或业务实现 |

独立 sqv 在 2026-10-14 13:33:50 UTC 开始，使用默认策略；APT 成功事务在 13:36:08 UTC 开始。APT 补采调用日志显示其自行传入 `--policy-as-of 2027-10-14`，本任务没有覆盖该策略日期，也没有回拨时钟。受限 keyring 的独立 sqv 诊断包含缺少其他并列签名公钥的提示；指定的 Debian 13 签名已满足 `--signatures=1`，不能把未验证的其他并列签名记作通过。

| 容器内文件 | SHA-256 |
| --- | --- |
| `/usr/share/keyrings/debian-archive-trixie-automatic.gpg` | `8dbd0029697f8c9b009eeb9a153c6536b62ca031fa0a5b4cec74e8d718fccef6` |
| `/usr/share/keyrings/debian-archive-trixie-security-automatic.gpg` | `be1a7981908ab9010352131fcbf101a9556f6a61db76a19a1c146d31ef2d72d8` |
| `/var/lib/dpkg/status`（签名 / 求解前后相同） | `56d3fd5a297bdf152d897f3b39dd7d573d9941e0e69df3279e4ad5aada17cdb4` |

这组运行关闭了固定 Debian 基础环境的签名策略、过期拒绝和五包模拟求解缺口，当时没有安装工具包。后续独立派生镜像的实际安装 / CLI 验证见第 2.6 节；GPT/FAT 文件操作和 T01 裸机编译仍未进行。

### 2.6 本地 Debian 工具镜像：构建与验收

2026-10-14 已按授权构建并保留任务专用工具镜像。构建单一入口为 [Dockerfile](../../tools/debian-image/Dockerfile)，由它调用 [build-image.sh](../../tools/debian-image/build-image.sh)；没有 Cargo / guest 业务入口。固定输入包括基础 digest、[snapshot.sources](../../tools/debian-image/snapshot.sources)、[五包清单](../../tools/debian-image/packages.tsv)和[基础 78 包清单](../../tools/debian-image/base-packages.tsv)。五包清单每行依次为包名、版本、架构、字节数、SHA-256；基础清单逐字来自第 2.1 节固定上游 rootfs.manifest，SHA 仍为 `d36f1afce31468d16ff66da178751c73bfd5347271f8411015f8b937cd3b1132`。

构建先核对 ARM64 / 基础清单，再用隔离 APT 配置认证固定 snapshot，下载且只接受五个精确包体。五个大小 / SHA-256 及 deb 内的 Package / Version / Architecture 均通过后，才以 `--no-download --no-install-recommends --no-remove` 安装；失败立即退出，不补装额外包或改用移动源。构建后核对原 78 包版本未变、总计恰为 83 包、dpkg audit 无异常；镜像保留构建来源与证据，删除本构建的索引和包体缓存。最终默认软件源也指向固定 snapshot，签名与日期检查保持启用，仅源内保留历史有效期例外。

| 交付 / 核对项 | 本次实测 |
| --- | --- |
| 本地镜像标签 | `radishroot/debian-tools:trixie-20261005-arm64` |
| 本地 manifest list / image ID | `sha256:cd67b70bf3a9c2f064349e7283a73412e726b053d309dc36f1960600e745395b` |
| 平台与大小 | `linux/arm64`；Docker inspect Size 为 142,257,179 字节，不是新增宿主实际占盘测量 |
| 五包安装 | gdisk 1.0.10-2+b1、dosfstools 4.2-1.2、mtools 4.0.48-1、libncursesw6 6.5+20250216-2、libpopt0 1.19+dfsg-2；新增 5、升级 0、移除 0 |
| 包体 | 五个下载共 706,292 字节，全部 SHA / 大小 / 包身份匹配第 2.1 节；没有安装 recommends / suggests |
| 完整包清单 | 83 项，原 78 项名称和版本逐字保持；运行容器再次查询相同。清单 SHA-256：`500dc039d96076bc642b2c15cb61d6b174c8f2336b2cfb895d94aae0dba8ac8f` |
| 构建输入清单 | packages.tsv SHA-256：`9f12b981a31ad4a8483b3b773c276b46808f306b648ea3e60075c6383de5f7c8`；镜像中 recipe.sha256 的五份来源文件与仓库逐字相同 |
| 工具运行 | sgdisk --version 为 1.0.10；mkfs.fat --help 显示 4.2；fsck.fat --help 正常输出用法；mformat / mcopy / mdir / mtype 的 -V 均为 4.0.48；七条命令均退出 0 |
| 链接 / 包状态 | 七个可执行文件的 ldd 无 not found；dpkg audit 为空；运行前后 dpkg status SHA 均为 `ad0073442b403d2841e06c534d76f169a893ffc84023e1f6e561cf8a19a0ff33` |
| 清理与外部状态 | 专用验证容器退出 0 后按完整 ID 删除，任务标签查询无残留；工具镜像、基础镜像与 Docker 构建缓存保留，没有 registry push |

镜像内 `/usr/local/share/radishroot-debian-tools/` 保存完整 `packages.tsv`、`package-bodies.sha256`、`recipe.sha256`、dpkg 状态哈希、APT 配置 / 更新 / 安装日志与 `build/` 下的五份构建来源。包的 copyright 和公共许可证文件保留，来源登记见[许可与来源](../governance/licensing-and-sources.md)。这些工具仅用于本地开发，不进入 RadishRoot guest 镜像；本轮没有发布或作分发许可结论。

已执行的构建入口（仓库根目录，需相应 Docker 执行 / 下载授权）：

```sh
docker build --platform linux/arm64 --progress=plain \
  --tag radishroot/debian-tools:trixie-20261005-arm64 tools/debian-image
```

本次运行验证使用上述不可变本地 image ID；以下命令可读取完整清单，容器退出即删除，不挂载宿主目录：

```sh
docker run --rm --network none --cap-drop ALL \
  sha256:cd67b70bf3a9c2f064349e7283a73412e726b053d309dc36f1960600e745395b \
  cat /usr/local/share/radishroot-debian-tools/packages.tsv
```

标签可被后续构建更新，运行证据绑定本次 ID；固定输入不保证包含构建时间 / provenance 元数据的整个镜像逐字重建为相同 ID。镜像只在本机保留，Docker 返回的本地 RepoDigests 不证明 registry 上已发布。2026-10-14 的工具版本 / 帮助和动态链接通过仅证明可执行入口可用，当时未创建测试盘；后续 GPT/FAT 文件操作证据见第 2.7 节，QEMU 安装后核验见第 2.8 节。Rust 安装后工具核验见第 2.9 节，项目编译及产品 AT 仍未执行。

构建脚本仅供上述 Dockerfile 在固定容器内执行，不在 macOS 宿主直接运行。APT 更新、五包体核验、安装和完整清单对照是构建内检查；表中的七条 CLI 命令、ldd 和运行前后状态比较是本次构建后的独立验收，不由 Dockerfile 或现有 PR Checks 自动执行。修改配方后，应核对新镜像的固定输入与包清单，并在新 ID 上重新执行对应工具验收，不能沿用旧 ID 的成功记录。`sh -n tools/debian-image/build-image.sh` 只检查 shell 语法；`python3 scripts/check-repo.py` 只检查仓库治理，两者都不能替代真实构建。

### 2.7 GPT/FAT 普通文件操作与独立读回

2026-10-19 按授权复用第 2.6 节不可变镜像 ID，使用任务专用普通文件完成制盘、合成文件写入、独立读回和损坏检测。候选代码为 `ee6bcff7daad66cb780a9b1fb3bff5837254e4a2`；未修改镜像配方或安装依赖，没有 QEMU / guest、宿主设备透传或挂载真实磁盘。

本地证据位于仓库忽略目录 `evidence/t01-disk-20261019-ee6bcff/`：`produce.sh` 为制盘步骤，`verify.py` 为宿主 Python 标准库只读检查，`damage.py` 创建新副本并记录精确损坏偏移，`check-damage.sh` 调用已有工具只读检查；`report.txt`、JSON、工具日志及 `SHA256SUMS` 保存结果与材料身份。这些是本批有限样本的验证材料，不是通用 FAT 实现、产品制盘入口或现有 CI 覆盖；大文件与本地材料不提交 Git。

| 检查项 | 实际结果 |
| --- | --- |
| 整盘与 GPT | `disk.raw` 为 1,073,741,824 字节 / 512 字节扇区；独立核对保护 MBR、主备 GPT 头及分区数组 CRC、主备数组一致性、分区类型 / 名称 / 边界；通过 |
| ESP | LBA 2048–264191，128 MiB FAT32；空文件系统，未放入引导程序；FAT 结构与检查通过 |
| DATA | LBA 264192–2097118，共 1,832,927 扇区；mkfs.fat 实际文件系统为 1,832,922 扇区，分区末尾 5 扇区不属于 FAT；容量检查通过 |
| 布局提示 | sgdisk 提示 DATA 结束位置未按 2048 扇区对齐，可能影响部分磁盘加密工具；此布局用至 GPT 最后可用 LBA，主备 GPT 与分区无重叠。本批不改变 MVP 契约或冻结未来产品制盘参数 |
| 合成材料 | 空目录；1649 字节跨扇区文本；41 字节带空格名称文件；52 字节 UTF-8 名称 `萝卜.txt`；1 MiB 二进制模式文件。写盘前确定各自大小和 SHA-256 |
| 独立读取 | 制盘容器退出后，宿主标准库解析 FAT32、双 FAT、备份引导扇区、FSInfo 签名、簇链、短名 / LFN；四文件的名称、长度和原始内容哈希均与独立预期一致，空目录成立 |
| 写入边界 | mtools 写入前后 DATA 之外的两段字节（包含 ESP、主备 GPT）SHA-256 相同；正常镜像在故障测试后保持原哈希 |
| 包状态 | 制盘容器前后 83 包名称 / 版本逐字一致，两个容器 dpkg status 前后均未变；未安装、更新或移除包 |
| 正常镜像 SHA-256 | `fe3cc43bb11e88b84929c8b5bd7b712fc925f2e3c7b9b3749eb244d89a678583` |

五个故障案例均由正常盘生成独立稀疏副本；逐字节对照证明只有声明偏移发生改变。工具检测将材料只读挂载，另核对检测前后哈希，未修复或格式化损坏盘。

| 故障案例 | 独立检查（CLI 均退出 1） | 外部工具实际行为 |
| --- | --- | --- |
| 主 GPT 头 CRC 损坏 | 主头无效，备份有效 | sgdisk 退出 0，报告 Main header ERROR，并在内存中使用备份 |
| 主备 GPT 头 CRC 均损坏 | 两头均无效 | sgdisk 退出 0，输出 Creating new GPT entries in memory，随后 No problems found；不能据此接受原盘 |
| 主 GPT 分区数组损坏 | 主数组 CRC 无效，备份有效 | sgdisk 退出 0，报告 Main partition table ERROR 和 CRC 问题 |
| DATA 主备 FAT 引导扇区的扇区大小清零 | 拒绝 FAT 几何参数 | fsck.fat -n 退出 1，Logical sector size is zero |
| 合成文本首字节篡改 | 文件内容与预期哈希不符 | fsck.fat -n 退出 0；结构完整不证明内容正确 |

**验收不能只取 sgdisk 的退出码或末尾 No problems found，也不能用 fsck.fat 的结构检查代替内容哈希。** 正常盘独立检查退出 0；五个损坏盘独立检查均退出 1，并核对具体失败类别。独立读取器的故障结果与原始 GPT CRC、预先生成的材料摘要及外部工具诊断一起构成本批证据，不声称覆盖所有 FAT/GPT 损坏模式。

两个容器均使用 `--pull never`、无网络、只读根文件系统、cap-drop ALL、no-new-privileges、1 CPU / 256 MiB / 64 PID 上限；仅挂载本任务目录。容器均退出 0，按完整 ID 删除后，任务标签 `com.radishroot.task=t01-disk-20261019-ee6bcff` 查询无残留。保留原工具镜像、六份 1 GiB raw、五份分区 FAT 文件及日志；稀疏文件实际占盘约 50 MiB，逻辑容量合计约 10.33 GB，精确清单见本地报告。不保留后台资源。

这关闭了已有工具制盘、独立读取及本批故障检测的缺口；不证明内核驱动、flush、guest 重启持久化、引导或安装成立，T01、M0 与产品 AT 均未因此通过。

### 2.8 QEMU 正常安装后的实测核验

2026-10-19，用户报告已完成正常 Homebrew 安装，授权核对版本、动态链接、默认 OpenSSL 与固件并更新文档。本轮没有执行安装 / 升级 / 卸载、修改共享链接或启动 guest。以下证据来自已安装文件、收据和真实 CLI；没有用户安装全过程日志，不补写下载 / post-install 成功过程，也不把历史预演当作安装结果。

| 核验项 | 实际结果 | 证据边界 |
| --- | --- | --- |
| 可执行文件 | `/opt/homebrew/bin/qemu-system-x86_64` 与 `qemu-img` 均报告 11.1.2；`file` 为 Mach-O arm64；系统仿真器 `codesign --verify --verbose` 退出 0 | 证明本机工具可运行及签名结构校验通过，不等于产品引导通过 |
| 安装版本与来源 | 第 2.2 节全部 30 项活动版本匹配候选；收据为 homebrew/core、arm64、poured_from_bottle；QEMU SBOM 的根 bottle digest 为表内 `a399faaf…9d0d33` | 不声称重新校验了下载归档；三项复用仍沿用既有安装身份 |
| 相对安装前状态 | 新增 27 份收据，对应 23 个新增包和 4 个升级版本；原 40 份收据逐字未变且未删除；安装前采集的链接中 42 条发生变化 | 与预演范围一致；不是安装器全部动作的日志或完整恢复备份 |
| 加速器 / 机器 | `-accel help` 仅列出 `tcg`；`-machine help` 列出 `pc-q35-11.1`，`q35` 为它的别名 | 后续运行候选使用精确机器名；未实例化机器、未冻结全部 CPU / 设备参数 |
| 显示后端 | `-display help` 列出 `none`、`curses`、`cocoa`、`dbus` | 没有 SDL / GTK；本轮未打开 GUI 或验证显示交互 |
| 依赖与库检查 | `brew missing qemu` 退出 0；QEMU 30 项集合加相关既有工具共 38 包的 `brew linkage --test` 退出 0，无缺失库 | 既有工具含 OpenSSL 3、Git、ripgrep、leveldb、librime、Ruby、CocoaPods、FFmpeg；不等于各项目功能回归通过 |
| 实际加载路径 | 对 QEMU、qemu-img 与 OpenSSL 3 / 4 的 Homebrew 动态库递归读取 35 个 Mach-O 的依赖及 LC_RPATH，绝对库路径均存在，无待解析的 `@rpath` / `@loader_path` 引用；QEMU `--version` 的 dyld 加载日志确认 libssh 与 OpenSSL 4 加载 | macOS 系统库由系统加载器处理；没有用文件系统缺少 dyld shared-cache 实体误报缺库 |
| OpenSSL 默认与并存 | 本次 shell 的 `openssl` 解析到共享入口并输出 4.0.3；`opt/openssl@3/bin/openssl` 仍输出 3.6.4；共享 bin、include、lib、pkg-config 与 CMake 的 OpenSSL 路径均解析到 4.0.3 | 核对的是本次进程 PATH 与文件路径；未执行各项目构建，也未改变用户 shell 配置 |
| CA 引用 | OpenSSL 3 / 4 的 cert.pem 均指向 `/opt/homebrew/etc/ca-certificates/cert.pem`，文件非空，289562 字节；核验前后摘要一致 | 只记录文件状态，没有对比安装前 CA 内容或验证实际 HTTPS 信任结果 |

QEMU 与 qemu-img 实际链接 `opt/libssh/lib/libssh.4.dylib`，该库链接 `opt/openssl@4/lib/libcrypto.4.dylib`；这里 libssh 的 `.4` 是它自己的 ABI 名称，不是 OpenSSL 版本号。已有 FFmpeg 仍显式链接 OpenSSL 3 的 `libssl.3.dylib` / `libcrypto.3.dylib`，相关库存在且链接检查通过。QEMU 的 SBOM 包含构建时较旧 libssh 的记录，而安装收据与实际链接对应当前 libssh 0.12.2_1；不能把 SBOM 的构建依赖当作当前运行依赖清单。

固件使用本次 QEMU 包内的 `share/qemu/firmware/60-edk2-x86_64.json`：接口为 UEFI，映射为 flash / raw，目标为 x86_64、`pc-i440fx-*` / `pc-q35-*`；两个实体路径均位于当前 QEMU keg 内且存在。文件尺寸与 SHA-256 先由 Python 读取，再用系统 shasum 独立复核一致：

| 已安装文件（相对 QEMU keg） | 字节数 | SHA-256 |
| --- | --- | --- |
| share/qemu/firmware/60-edk2-x86_64.json | 770 | `455a4a2212f79f01c843bb1dc7d520862331f912fe37a33edbe1bff8c31de8fe` |
| share/qemu/edk2-x86_64-code.fd | 3653632 | `33090cc07675baa5190d9f1e84bf5176b33bcbfa9bacac522961150cdb6dbb2a` |
| share/qemu/edk2-i386-vars.fd | 540672 | `5d2ac383371b408398accee7ec27c8c09ea5b74a0de0ceea6513388b15be5d1e` |
| share/qemu/edk2-licenses.txt | 42903 | `1ddeaed2e7d2e9ecb960bdfc1b8ee45387aff70d056d985d145949af3951657c` |

固件代码与 VARS 均不同于第 1 节的 UTM 样本；VARS 尺寸也不同，不混用。后续每次 guest 运行从此模板复制独立 VARS，代码只读；本次没有写模板或做 UEFI 启动验证。已读取 QEMU 的 LICENSE / COPYING / COPYING.LIB 和 EDK II 汇总许可文本，登记见[许可与来源](../governance/licensing-and-sources.md)，不将 QEMU 许可代替固件许可。

本地证据位于忽略目录 `evidence/t01-qemu-20261019-8909c35/`，包括步骤脚本、退出码、收据、静态 / 实际加载路径、固件摘要和前后基线，连同任务缓存约 40 MiB。核验前后 67 份收据、9789 条采集链接、Homebrew commit 与 CA bundle 摘要完全一致。`brew linkage` 首次提示自动开启开发者模式；核对发现持久设置未写入，配置文件修改时间早于本轮。随后仅在检查进程设置 `HOMEBREW_DEVELOPER=1` 复验，配置哈希 / 修改时间不变且持久键仍缺省；没有执行全局模式切换。检查只使用已缓存元数据，没有下载软件或启动后台资源。

本节关闭 QEMU 版本、依赖缺失、默认 OpenSSL 与固件文件身份的核验缺口。真实 guest 启动 / 显示、网络 / 存储行为、RadishLex 打包及各项目功能兼容性仍未验证；T01、M0 与产品 AT 不能因此记为完成。

### 2.9 Rust nightly 安装后工具核验

2026-10-19，用户报告 Rust 安装完成，授权核对版本、组件、裸机 target 和链接器并更新文档。本轮只执行已装工具的查询与文件检查，没有运行安装器、下载发行归档、创建 Cargo 工程或编译源文件。工具链位于 `~/.rustup/toolchains/nightly-2026-10-13-aarch64-apple-darwin/`；下述路径除另注外均相对此目录。

| 核验项 | 实际结果 | 证据边界 |
| --- | --- | --- |
| rustc | `1.101.0-nightly (e9bbadf68 2026-10-12)`，完整 commit `e9bbadf6824e65b3583c2dda3a0926ec76df9143`；host 为 aarch64-apple-darwin，LLVM 23.1.3 | 版本查询通过，尚未编译项目 |
| Cargo | CLI 输出 `1.101.0-nightly (29c5daa1a 2026-10-07)` | manifest 的 Cargo 包版本为 `0.102.0-nightly`，与 CLI 展示版本分别记录；commit 一致，不把包版本误写成 CLI 版本 |
| rustfmt / Clippy | rustfmt `1.11.0-nightly`，Clippy `0.1.101`，均报告 e9bbadf682 / 2026-10-12 | 只验证工具启动，未对项目执行格式化或静态分析 |
| 七项组件 | rustc、cargo、宿主 rust-std、裸机 rust-std、rust-src、rustfmt、clippy，安装配置与候选集合完全一致 | manifest 中名称为 rustfmt-preview / clippy-preview；没有以 rustup 显示名差异误报缺失 |
| 裸机 target | installed 查询包含 `aarch64-apple-darwin` 和 `x86_64-unknown-none`；后者 lib 目录含 core / alloc / compiler_builtins 各一份 rlib 与 rmeta | 六文件存在且非空；三个归档内共 431 个 ELF 对象头为 ELF64、小端、x86_64、可重定位；不是实际链接或运行证明 |
| rust-src | `lib/rustlib/src/rust/library/` 中 core、alloc、std 的 src/lib.rs 存在且非空 | 文件身份记录于证据；目标使用预编译 core，T01 最小编译不必先启用 build-std；使用 alloc 仍需 allocator |
| 内置目标配置 | arch=x86_64、64 位、std=false、panic=abort、disable-redzone=true、code-model=kernel、linker=rust-lld、linker-flavor=gnu-lld | 来自已安装 rustc 的 target-spec-json；没有创建自定义 target 或修改目标配置 |
| 链接器 | `lib/rustlib/aarch64-apple-darwin/bin/rust-lld -flavor gnu --version` 输出 LLD 23.1.3，LLVM commit `aab11ee0ea5ea9a1d462ad0bc1fae9d9bb643019` | rustc / Cargo / rust-lld 均为原生 arm64 Mach-O；dyld 日志确认链接器加载同一 nightly 内的 libLLVM；未执行目标链接 |
| 默认与显式选择 | 1.96.0、1.97.1 与新增 nightly 并存；默认仍是 1.96.0，本次进程 RUSTUP_TOOLCHAIN=1.96.0；显式 +nightly 查询命中正确 sysroot | 本轮未改默认、全局 profile、目录 override 或 shell；后续 xtask 及其子命令须使用相同工具链选择 |

安装前保存的官方日期清单 SHA-256 为 `1919aa356b8e4a07d05fc702cd543c3d956d7caf5b3d80caa2a74e9c5d3b114c`。安装后的 multirust-channel-manifest.toml 不能与原文作全结构等同判断：本地版本缺少 artifacts / git_commit_hash 等字段，并补有空 components / extensions。逐项比较七项选定组件的日期、版本、available、gzip / xz URL 与摘要均相符；这是元数据身份核对，不是重新校验发行归档或全部已装文件来源。六个裸机库文件与 rust-lld 的实测 SHA-256 已经 Python 和系统 shasum 两路核对。

已读取随包 README 的许可说明并保留 COPYRIGHT.html、COPYRIGHT-library.html 与 licenses/ 文本，见[许可与来源](../governance/licensing-and-sources.md)。原工具链保留；核验前后 rustup settings 摘要、三套工具链目录清单及合计 35 份配置 / 组件元数据摘要一致，不扩大为安装前后全部文件逐字不变证明。

本地证据保存在忽略目录 `evidence/t01-rust-20261019-bac6c12/`，包括只读辅助脚本、14 项查询的命令 / 退出码、链接器实际加载输出、安装元数据、目标归档头检查、文件摘要与随包许可，约 16 MiB；不保存工具链二进制或目标库副本。没有后台资源。这关闭安装后工具核验缺口；最小内核实际编译、最终 ELF 链接、宿主 / 内核依赖隔离和产品运行仍未验证，T01、M0 与产品 AT 均未因此通过。

### 2.10 T01 工作区与真实链接验证

2026-10-25，用户授权按既有方案实施 T01、完成必要验证并同步文档，明确不提交或推送。本批使用已安装 nightly，不安装工具、引入第三方 crate、修改默认工具链或启动 guest。实际执行宿主为 aarch64-apple-darwin；Linux 仅同步了 CI 安装与验证入口，尚无运行证据。

workspace 包含 radishroot-kernel 与 xtask，版本继承根 workspace.package.version（26.10.0-dev），publish=false。Cargo.lock 由 `generate-lockfile --offline` 生成，实际 metadata / tree 确认两个包均无外部依赖和自定义 features。裸机入口 no_std / no_main、不分配堆；目标沿用预编译 core、kernel code model、无 red zone、panic=abort，项目 target flags 指定 static relocation 与非 PIE。build.rs 使用宿主标准库，不将 std 引入 guest。

| 验证 | 本批结果与边界 |
| --- | --- |
| 工具链选择 | 文件指定 nightly-2026-10-13；xtask 对照自身编译器 commit / host、rustup 项目文件来源、安装组件与目标，再用同一 rustup run 执行子命令；默认及进程外 RUSTUP_TOOLCHAIN 仍为 1.96.0 |
| 检查 / 宿主测试 | fmt、分别指定包 / target 的 check 与 clippy -D warnings 通过；13 项宿主测试覆盖参数、缺工具 / target、配置、ELF 正负例、子进程失败 / 信号 / 超时和输出冲突 / 符号链接 |
| dev 干净链接 | ELF 8,752 字节，SHA-256 `c4d1ececdf143cdbd108f951179daa1d7c6a997688fca063d78dfd655462ee26`；有效 RX LOAD 的文件 / 内存长度均为 6 字节，文件偏移 4096 |
| release 干净链接 | ELF 4,648 字节，SHA-256 `a57e47137d2e2f09e504797f3ea6073708d1836b082f21661050ffcae7e64bc8`；有效 RX LOAD 的文件 / 内存长度均为 4 字节，文件偏移 4096 |
| 独立复核 | 两种 profile 均为 ELF64 little-endian x86_64 ET_EXEC；Python struct 直接读取头 / program headers / symbol table，对照手写期望、LLD map 和系统 file；entry 与 _start 同为 0xffffffff80000000，LOAD 按 4 KiB 对齐，无动态段 / RWX；本例无 rodata / data，空段省略 |
| 实际入口拒绝 | 直接运行已编译 xtask 并传合成错误活动工具链 / RUSTFLAGS，分别返回 1 且未启动 Cargo 子命令；未知命令与非法超时返回 2；本地 CI install 拒绝返回 2。缺组件等列表情形使用独立合成输入测试，没有卸载用户工具 |
| 进程与输出 | 子进程独立进程组，默认 120 秒；超时返回 124、停止组并等待直接子进程。测试验证后代不能在超时后写标记；原始状态 / 信号及 PID 留在日志；独占输出冲突与符号链接拒绝 |
| 仓库 / CI | 本地治理检查及 14 项回归通过；两份根入口一致；CI 精确包含 repo-hygiene / rust-checks，聚合拒绝缺项、失败、取消、跳过及未知组件。实际 Ubuntu Actions 未执行，不借用旧治理运行作为 Rust 证据 |

本地复核调用了 CI 的 verify 辅助入口，它从 TOML 读取 channel 并依次调用相同的四个 xtask 命令；未调用 CI install。CI 使用 Python 3.11+ tomllib；安装仅允许在显式 GitHub Actions 步骤中进行，后续入口均锁定 / 离线且关闭自动安装。当前宿主工具面向 macOS / Linux Unix 进程组，不宣称 Windows 支持。

证据保存在忽略目录 `evidence/t01-workspace-20261025-e924ee1/`：独立 verify_elf.py、dev-elf.json / release-elf.json、entry-rejections.json、最终运行日志、产物及 map 副本、source-manifest.json 与 SHA256SUMS。最终四次入口的原始输出目录为 `target/t01-66377-1792904192915895000/`（check）、`target/t01-66665-1792904194387198000/`（test）、`target/t01-66825-1792904195976349000/`（dev）、`target/t01-67002-1792904196503277000/`（release）。候选为 e924ee1 加本批未提交文件的内容摘要，不将 HEAD 单独当作实现版本。

初次 Clippy 因两处手写取模对齐检查被拒绝，改用整数 is_multiple_of 后通过；独立复核脚本最初假设旧 Cargo 的 build 输出目录形式，读实际目录后改为在本次输出内定位唯一 kernel.map，未修改产物或放宽 ELF 断言。失败与最终成功日志分开保留。T01 的本地构建门槛已通过；高半区静态地址不证明分页、物理装载、栈或引导成立，M0 / AT01 / AT23 仍未通过。

### 2.11 T02 引导与失败验收

2026-10-25 接续 T01 提交 5b64eac，按明确授权引入 limine 0.6.5、uart_16550 0.9.0、bitflags 2.13.2，下载 Limine 12.9.4，并运行既有容器 / QEMU。nightly、全局工具链及 Homebrew 环境未变；依赖缓存隔离于 work/cargo-home。本节候选为该 HEAD 加未提交源码摘要，不将 T02 归入旧提交。

版本与摘要的可执行单一源是 [Cargo.lock](../../Cargo.lock)和 [tools/boot/manifest.tsv](../../tools/boot/manifest.tsv)。Limine 归档 SHA-256 为 `9880cc04681262214db9b824ed8a5c55296955027d8caa9f55ab52a6dd85d6a0`，BOOTX64.EFI 为 `8a7214bfd8b9a044b780f1e71b2752dc12ecc25c06b9cf39ac6a0a341c802282`；固定白名单校验 LICENSE / 3RDPARTY.md。许可及来源见[对应清单](../governance/licensing-and-sources.md#t02-已引入的引导组件)。

| 验证层 | 实际结果与边界 |
| --- | --- |
| 构建与宿主 | 16 项 xtask + 4 项 kernel lib 测试、fmt、宿主 / 裸机 check 与严格 clippy（含 boot-test）通过；本机 ci-rust.py verify 四入口通过。CI install 只补 `fetch --locked`，未运行远端 Ubuntu job |
| ELF | dev 为 1,624,056 字节、SHA-256 `10912198585e517eb8a1cee03c318b7bd61dbf9cab52eb961067d45d2feb59d1`；正常 release 为 26,824 字节、SHA-256 `5b7105d6a45e4f49030817a15662f0b0b6fef3615824b520ed1264c3e61c1b43`。独立 Python struct / symbol / map、file、shasum 验证 ET_EXEC、RX / R / RW 三段、无动态段 / RWX、入口在 text；T02 不再要求 _start 必须位于 text 首字节 |
| 工具与镜像 | 已有 Debian 镜像 ID 末尾 95b，完整身份由 manifest 校验；5 张专用 1 GiB GPT raw，ESP 128 MiB，DATA 剩余。QEMU 11.1.2 / pc-q35-11.1 / TCG / qemu64，1 vCPU / 512 MiB，VGA + modern VirtIO-blk，只读盘；沿用已核对的 EDK II code / 全新 VARS，无网络 / GUI |
| 正常启动 | 同一 release 镜像连续 10 次从新 VARS 进入内核；每次 32 段内存图、478,855,168 字节 usable、内核区域 kind=6、framebuffer kind=7，1024×768×32 / pitch 4096；reclaim=none。所有非 usable 类型保留，未建立分配器 |
| 负向启动 | 独立 boot-test release SHA-256 `81108f4267ae3a32a28d718941ffd22655c9d5756bb16d36ef4ee50cd72d3294`；4 张隔离盘分别注入协议不支持、缺必要响应、pitch=0、panic，得到 BOOT_PROTOCOL / BOOT_RESPONSE_MISSING / BOOT_FB_GEOMETRY / BOOT_PANIC，无 READY。注入复用生产校验路径，不是运行真实旧版 bootloader 或破坏任意指针映射 |
| 独立读盘 | Python 标准库读取主 / 备 GPT、CRC、布局、FAT mirrors / backup / FSInfo、8 个 ESP 文件与空 DATA；5 张盘全部通过。串口独立复核 10 正常 + 4 失败；正常盘启动前后哈希一致。最终 clippy 整理后重建的正常 / 故障 ELF 与 VM 候选逐字节相同 |
| 退出与资源 | 14 次 guest 都在终态后由宿主终止自身 QEMU 进程组并 wait；未发生超时，不把 signal 9 记成 guest 正常关机。容器 --rm、失败时按唯一名称清理；本批进程 / 容器已回收，大盘、缓存和证据留在忽略目录 |

成功套件为 `target/xtask-80390-1792905921433080000/`。最终静态检查 / 宿主测试 / dev / release 分别为 `target/xtask-82030-1792906031116898000/`、`target/xtask-82305-1792906033407006000/`、`target/xtask-82540-1792906035848953000/`、`target/xtask-82737-1792906036900443000/`；最终故障重建在 target/t02-final-fault-20261025。独立证据包为 `evidence/t02-boot-20261025-5b64eac/`，含独立读盘 / 串口 / ELF 脚本、结果、源码快照、日志和摘要；大盘不重复复制。

首轮真实启动确已进入内核，但固件 ANSI 输出与 ENTER 连行，严格宿主读取拒绝；修正内核先输出换行后才取得完整通过证据。开发链接最初因 .got orphan 拒绝，明确将必要 GOT 放在 RW 段；clippy 三项结构 / 表达检查修复后通过，未禁用检查。Docker 在沙盒中不可访问，获得同一范围的运行许可后执行；失败记录独立保留，不计算为通过。

这些证据关闭 T02 本批通过条件，并给 AT01 提供当前候选证据；T03–T05、M0、AT23 以及正常关机 / 写回 / 图形 / 安装仍无通过声明。硬件映射和响应对象生命周期仍依赖受信 Limine 交接，边界检查不声称安全解析恶意 bootloader 任意指针。

### 2.12 T03 内存、PCI 与 DMA 边界验收

2026-10-25，接续已提交的 T02（63e2193），按明确授权完成本地 T03。固定工具、Limine、固件与 QEMU 参数沿用第 2.11 节；仅新增已批准的 19 个 crate 和相应 lockfile / 许可文本，没有更新已有依赖、全局工具链或宿主设置。精确集合与功能开关见 [MVP T03](../mvp-plan.md#t03-本批实施契约)，来源见[许可登记](../governance/licensing-and-sources.md#t03-已引入的内存与设备组件)。隔离缓存仍在 work/cargo-home；xtask 没有新增外部运行依赖。

| 核对项 | 实际结果 |
| --- | --- |
| 物理页 / 堆 | 正常候选内存图 34 段、usable=478699520；独立按整页、低 1 MiB 和 512 MiB 上界核算可分配 116710 页。1 MiB 堆物理起点 0x100000；两页测试起点 0x200000、16 KiB 对齐；实际写入 / 读回、释放后计数通过 |
| PCI / MMIO | 固定 00:02.0、1af4:1042；6 个 capability；BAR1=0x81011000 / 0x1000，BAR4=0xc000000000 / 0x4000。UC / NX 新映射、真实寄存器读取通过，features=0x10130006e74、queue_size=256；bus_master=0，未创建队列 |
| HAL / 隔离 | 两页清零分配、512 字节 Both bounce、清空原缓冲后 CPU copy-back、未提交取消和精确释放通过。超时状态注入同时拒绝 unshare 和原始 dma_dealloc，保留原缓冲及 bounce 到 halt；不是设备实际 DMA 或超时实验 |
| 正常 / 失败 | 10 次正常启动均达到 T03 READY；4 类 T02 故障回归通过；t03-invalid-range / t03-bad-capability / t03-dma-timeout 分别得到 MEM_RANGE / PCI_CAPABILITY / DMA_IN_FLIGHT，均无 T03 READY |
| 本地 Rust | fmt、宿主 / 裸机 check、严格 clippy、17 项 xtask 与 11 项 kernel lib 测试、dev / release 全新链接均通过；本机 ci-rust.py verify 成功，远端 Ubuntu Actions 未运行 |
| 独立 ELF | dev 4216968 字节，SHA-256 `1e63e1662b2de88689f7f608ca786256c0ff12764ac47193fac19627d56b5b7e`；release 115168 字节，SHA-256 `26b721a90cc01129a7fc28a09854c662ba5b6d4042e3b19122c4072cde20587b`。header、符号、LLD map、file / shasum 一致；静态 RX / R / RW，无 RWX 或动态段；独立构建 release 与 VM 候选相同 |
| 独立磁盘 | 8 张 1 GiB 稀疏盘，每盘主备 GPT CRC、分区范围、FAT、28 个 ESP 文件与空 DATA 通过；包括 23 份完整 crate 许可文本。正常盘前后 SHA-256 `16564880546ade65958277d223b8e4492510cd9f0783a45c49584155db023e53` 相同 |
| 资源 | 成功套件实际分配 6422528 字节；每次全新 VARS、只读盘、1 vCPU / 512 MiB、60 秒上限；约 95 秒完成全套。本次记录的 QEMU PID / 容器名无残留，宿主终止与 wait 不代表 guest 正常关机 |

完整 VM 运行在 `target/xtask-4531-1792908412840199000/`；check / host-test / dev / release 分别为 target 下的 xtask-2119-1792907937346940000、xtask-2649-1792907943234116000、xtask-2889-1792907945368498000、xtask-3337-1792907952139744000。初次单次运行及早期编译失败另行保留。独立证据在 `evidence/t03-platform-20261025-63e2193/`，含源码内容清单、日志 / ELF 副本、GPT / FAT / 串口 / ELF 复核脚本、清理记录和 SHA256SUMS；精确包元数据与许可复制摘要在 `evidence/t03-preflight-20261025-63e2193/`。候选仍含未提交源码，HEAD 不能单独代表它。

T03 只在固定四级分页、单 BSP / IF=0、root bus 0 下验收；映射与页表生命周期依赖受信 Limine。上游 PciTransport Drop 有无界复位循环，当前以 ManuallyDrop 和 100000 次状态轮询控制停止，保留映射 / claim 到 halt；真实队列与设备 DMA 的完成、超时、复位和释放仍是 T04 的必要工作。AT03 / AT23 / M0、文件系统、写回、正常电源流程、GUI、安装与真机均未通过。

### 2.13 T04 块存储与 GPT 验收

2026-10-25，先提交 T03 为 a37b3ef，再按明确授权实现本地 T04。新增 8 个精确 GPT 依赖，共 30 个 registry 包；既有版本 / checksum 不变，gpt_disk_io 无 std / alloc，xtask 仍只用 std。用途、特性与许可见 [MVP T04](../mvp-plan.md#t04-本批实施契约)及[许可登记](../governance/licensing-and-sources.md#t04-已引入的-gpt-组件)。无新的工具安装、全局修改或外部发布。

| 核对项 | 实际结果 |
| --- | --- |
| 块设备 | 固定唯一 modern VirtIO-blk、512 字节块、2097152 扇区、16 项 queue、FLUSH 协商；真实 used token / status 验证，单 outstanding 请求；写入拒绝与容量检查在提交前完成 |
| GPT / 分区 | MBR、主备 header / array CRC、互指、范围、GUID 与重叠校验；DATA 为 264192 + 1832927 扇区，ESP 为 2048 + 262144 扇区；完整一致才允许写，单份格式损坏只读降级，两份损坏或冲突拒绝，不自动修复 |
| 写入 / flush / 读回 | 专用 DATA 尾部 4096 字节，以 0xcc 初始化；1024 字节对齐写后，在偏移 1023 处写 1000 字节。实际 flush 成功、30 次请求；guest 读回 checksum=0x52c1276bd54e4b2b。宿主比较整盘精确期望，重启同盘只读 13 次请求再验证；ESP / GPT / 非目标字节不变 |
| 失败 / 资源 | 越界 6 项与只读拒绝未提交 IO；真实 unsupported 响应可识别。超时实际提交请求后隐藏 used 观察，保留 queue / bounce / 原缓冲，拒绝释放与复用后 halt；正常路径读回 status=0、关闭 bus master 后释放，allocations=0 / shared=0。缺 FLUSH 用例为明确能力拒绝注入 |
| 本地 Rust | fmt、宿主 / 裸机 check、严格 clippy、19 项 xtask + 20 项 kernel lib 测试、dev / release 全新链接通过；本机 ci-rust.py verify 成功，Ubuntu Actions 未运行 |
| 独立 ELF | dev 5081112 字节，SHA-256 `256956d936fe271ea2f3f06a9992b649cd33f8d143e81ef78758a713482ee68b`；release 177792 字节，SHA-256 `e4146371500b07838e9a8d97ff50a3f94809f014f187b5b54a15c472c8230819`。独立 header / symbol / map / file 核对静态 RX / R / RW，无动态或 RWX；两个 VM 分组内核与最终构建一致 |
| 独立磁盘 | Python 标准库独立复核 16 张引导 / 源盘的主备 GPT、FAT、每盘 36 个 ESP 文件（31 份 crate 许可），以及 4 张数据副本的全盘字节；不导入生产 guest / xtask 代码。GPT 故障 patch 由独立 zlib CRC 计算，所有非目标字节不变 |
| 覆盖组成 | 10 次正常 + 7 个既有故障取自第二次完整运行，随后该套件在 GPT 降级请求计数检查处失败；修复宿主验收器并补回归后，7 个 T04 用例通过 storage-only 定向复跑。内核没有因该修复改动，ELF 字节一致；不声称最终完整 test --vm 单次返回成功 |
| 资源 | 累计 36 盘 / 46 次启动尝试，盘逻辑容量均为 1 GiB、实际分配共 77512704 字节；用户已扩额至 40 盘 / 60 次。任务 PID / 容器回收，VARS / 日志 / 盘保留；不触及物理盘、用户资源或全局设置 |

只读引导盘由固件经 virtio-scsi / scsi-hd 读取，内核仅操作唯一 VirtIO-blk 数据盘。最初使用 ide-hd 被 QEMU 明确拒绝只读 backend，在进入 guest 前退出；修复连接方式后取得真实写入与重开证据。随后验收器把所有正向路径统一要求至少 6 次请求，错误拒绝了主 header CRC 无效而跳过主数组的 5 次请求路径；现在按 probe=6、write=30、reopen=13、primary-gpt=5 精确检查，回归同时拒绝多余请求与未释放分配，没有放宽设备停止 / flush 条件。

最终宿主检查、测试、dev / release 构建分别在 target/xtask-71032-1792910548197340000、xtask-71597-1792910554435240000、xtask-71920-1792910558076073000、xtask-72464-1792910563116662000。普通与既有故障分组在 `target/xtask-50967-1792910327737635000/`；T04 定向成功在 `target/xtask-69790-1792910523904326000/`；首次探测和只读 backend 失败另存于 xtask-44040-1792909866261728000 / xtask-48015-1792910071125534000。独立脚本、源码内容摘要、日志副本、ELF、清理报告与 SHA256SUMS 在 `evidence/t04-storage-20261025-a37b3ef/`，依赖原始身份在 `evidence/t04-preflight-20261025-a37b3ef/`。

T04 只验证固定平台的块存储闭环；轮询为次数预算，不宣称真实时钟超时。超时保留到 halt，不等于设备已停止 DMA；缺 flush 与超时注入分别注明机制。宿主终止后重开同一盘不代表正常电源循环，DATA 块模式测试不代表 FAT 文件语义或文件系统断电一致性。T05、AT03 / AT23 / M0、GUI、安装、其他平台仍未通过。验收时 T04 源码尚未提交，原候选身份由 a37b3ef 与源码摘要共同确定；随后按用户要求提交，原始证据保留，不改写历史快照。

### 2.14 T05 FAT 持久化与独立读盘验收

2026-10-25，基于 dev / 4bacb57，工作区初始干净、领先本地 origin/dev 4 个提交。按本轮明确授权增加 FAT 候选并执行专用 VM 验证；未提交、fetch、push、PR 或发布。用户重新批准了 T05 依赖与资源，不沿用 T04 的运行额度；原有测试盘、失败材料和依赖版本保留。

| 冻结项 | 本批验证的组合 |
| --- | --- |
| 编译与引导 | nightly-2026-10-13、x86_64-unknown-none；Limine 12.9.4 / limine 0.6.5 / protocol revision 6；固件哈希仍以 tools/boot/manifest.tsv 为准 |
| 设备与 GPT | virtio-drivers 0.13.0、modern PCI、16 项队列、512 字节扇区、真实 FLUSH；gpt_disk_io 0.17.0，无 std / alloc；沿用 GPT 主备与 DATA 边界校验 |
| FAT | fatfs 0.4.0，Git commit `38b3a7950bf0e765e34286d1dfe76c519ee347e2`；仅 alloc / lfn / unicode，无 std / chrono。30 个既有 registry 包逐项不变，仅新增 1 个 Git 包；MIT 文本随 ESP 保存 |
| 镜像与宿主 | 1 GiB raw / GPT；ESP LBA 2048–264191，DATA LBA 264192–2097118；FAT32 / 512 字节，DATA 每簇 4096 字节；QEMU 11.1.2、pc-q35-11.1、TCG、qemu64、1 vCPU / 512 MiB、cache=writeback、aio=threads、无 snapshot |
| 独立工具 | manifest 固定 Debian 镜像；mtools 4.0.48-1、dosfstools 4.2-1.2。guest 退出后以只读 bind 读盘；mdir / mcopy 比较名称、长度、原始字节；分区副本 fsck.fat -n；Python 标准库另核对 GPT、FAT、ELF 和合成期望 |

| 验证层 / 案例 | 实际证据 |
| --- | --- |
| 宿主与裸机 | fmt、宿主 / 裸机 check、严格 clippy（含 boot-test）、21 项 xtask + 28 项 kernel lib 测试通过；dev / release 全新链接及独立 ELF 复核通过。没有运行本轮远端 Actions，也没有重跑本机 ci-rust.py 聚合入口 |
| 正常 FAT 写入 | 读取预置 seed.txt（23 字节），新增 11 文件共 1055220 字节；跨扇区二进制 4099 字节、UTF-8 内容 2425 字节、one-mib.bin 1048576 字节。全部文件及目录元数据显式写回、卸载及最终设备 flush 成功；49628 次流操作、27147 次块请求、111 次成功 flush；无首错或被阻止的后续调用 |
| 同盘重开 | 使用同一 DATA 副本，新的 VARS、只读 backend 重新启动；12 文件精确读回，5474 次块请求、0 写入字节 / 0 flush；整盘 SHA-256 与上次写入后相同。两个时点的独立 mtools 提取与 fsck 均通过 |
| 只读与坏 FAT | 创建新文件在 DATA 入口以 BLOCK_READ_ONLY 拒绝，首错保留 Create 阶段，无设备写入 / flush；原盘摘要不变。主备 BPB 的 bytes_per_sector 清零后返回 FAT_CORRUPT，不修复；整盘摘要不变，独立 Python 同样拒绝几何参数 |
| 文件目录项写回失败 | 1649 个内容字节已确认写入后，在 FileSync 的下一次流写入注入失败；锁存原始阶段，阻止 3 次后续调用，无 READY。mtools 读到 failed.txt 长度为 0；fsck -n 记录一个未引用簇及脏标记，退出 1，明确未修改磁盘 |
| 卷 FSInfo 写回失败 | 11 文件内容及目录项写完后，在 VolumeSync / offset=512 注入写失败；阻止后续析构写回，无 READY。独立文件内容可读且相符，但 fsck 报告脏标记和过期空闲簇统计（228661 / 实际 228393），退出 1；保留失败结论 |
| 最终设备 flush 失败 | 完成卷写回及卸载后将最后一次请求类型改为 unsupported，取得真实负响应，阶段保留 Flush / DeviceFlush，无 READY；先前已有 110 次 flush 不能替代最后一次。独立文件和 fsck 均可通过，仍报告持久化未确认 |
| 既有行为 | 7 个 T04 存储用例完整分组回归通过；另一次默认构建只读启动通过，默认入口未写 FAT。所有正常返回均确认设备复位、bus master 关闭、allocations=0 / shared=0；T04 超时用例继续隔离并 halt |
| 独立结构与边界 | 17 张引导 / 源盘的 GPT、FAT、每盘 37 个 ESP 文件通过（含 32 份 crate 许可）；正常 DATA 的 12 文件经独立 Python 再验证。6 张 T05 DATA 副本所有分区外字节与源盘相同；原有 59 张测试盘均存在 |

名称实测冻结：每分量 1–255 个 UTF-8 字节、BMP 字符；255 个 ASCII 或 85 个三字节汉字可创建，256 个 ASCII / 86 个汉字及补充平面字符拒绝。中文、空格与大小写保留；ReadMe / readme、Straße / STRASSE、长名短别名、已有文件及目录共 5 项碰撞拒绝，8 项非法 / 超长路径拒绝。`é.txt` 与 `e` + combining acute 名称不同且内容分别保留，不做 Unicode 规范化。同目录和跨目录文件重命名通过；库对仅大小写重命名返回 no-op，不承诺改名。跨卷、跨目录目录迁移、覆盖原子性、中文输入 / 字形显示均不在本次结论内。时间戳仅为库默认 1980-01-01，不代表真实创建时间。

最终 dev ELF 为 7022952 字节，SHA-256 `d23dd126f3837ac85e4f9c7b93b78dca699ab7ad745bda13cc43e364085d17b2`；release 为 178992 字节，SHA-256 `e227730071d636cd247e84a08fbc5e3aabb62d364988a655e24f38c8808d037b`。独立 header / symbol / LLD map / file 一致，静态 RX / R / RW，无动态段或 RWX。两个 VM 分组所有 boot-test 内核的 SHA-256 均为 `7eca17f7a30b6855ef2ad5f3ac6c40242c5541fa190656f3fb867d0c12d71440`；普通启动与独立 release 构建逐字节相同。

T05 成功分组位于 `target/xtask-92988-1792912024474624000/`；T04 回归为 `target/xtask-97592-1792912230948893000/`；默认启动为 `target/xtask-27641-1792912462909417000/`。最终 check / host-test 为 target 下 xtask-31926-1792912933128723000-0 / xtask-31927-1792912933129705000-0；dev / release 构建为 xtask-26477-1792912386451718000 / xtask-26976-1792912426985590000。证据入口为 `evidence/t05-fat-20261025-4bacb57/`，依赖身份为 `evidence/t05-preflight-20261025-4bacb57/`。证据包含源码清单、日志、ELF、独立读取脚本及结果、文件摘要、资源检查和 SHA256SUMS；大盘仍保留在原 target 路径。

资源实际使用：27 张 1 GiB raw / 15 次启动；raw 实际分配 93159424 字节，包含保留的 FAT 分区材料合计 203735040 字节（约 194.30 MiB），低于本次 32 盘 / 32 次 / 1 GiB 实际分配上限。每次启动均在 60 秒内观察终态并回收；容器无网络、1 CPU / 256 MiB / 64 PID。本任务 PID 与容器名经只读查询确认无残留，不清理新旧磁盘、既有 Docker 服务或其他用户资源。

首次 clippy 报告非 Drop 类型的显式 drop，改用借用自然结束后通过；两次沙盒 VM 入口均在 Docker 查询处因权限被拒绝，没有启动 guest 或生成磁盘，提升同目标权限后分组通过；这些失败日志保留。最终宿主复验在 xtask-28821-1792912707628335000 暴露了并行测试的同时间戳目录碰撞；为目录名增加原子序号，补同时间戳 16 并发回归后通过。VM 验收后仅修正宿主目录命名及回归测试，内核 / 已验收 ELF 未改变。没有放宽存储断言、删除故障覆盖或将环境拒绝当作产品通过。

**结论边界：**T05 本地门槛通过、AT02 在固定同盘重开方式下取得证据；不是完整 test --vm 单次运行，也不替代正常电源流程。M0、AT03 / AT23、T06 及后续图形 / 安装未通过；本批不进入 T06，不提交或推送。FAT 失败可留下部分内容和不可达簇，未提供断电事务保证。候选身份是 4bacb57 加源码内容清单，不能仅以 HEAD 代表未提交实现。

### 2.15 M0 收口证据核对

2026-10-25，按用户要求汇总 T01–T05 与关联 AT，只读核对既有证据并提出补验方案。候选为 dev / `0e5600e6f923b3e3c30a3ce7975987650f235880`；开始时工作区干净、暂存为空，领先本地 origin/dev 5 个提交，未刷新远端。此次没有运行构建、宿主 Rust 测试、VM 或容器，没有创建测试盘，也没有进入 T06。

**完整性与候选对应：**五份证据包的 SHA256SUMS 分别为 211、468、652、929、1061 条，共 3321 条，全部匹配。T05 的 118 项源码清单逐项对照 `0e5600e`，只有 current 与月度日志的提交状态文字变化，生产代码、配置、依赖与验收器一致。证据清单校验不等于重放测试，也不涵盖未列入清单的大盘；本轮另用独立 Python 期望只读比较最新 T04 回归的四张 DATA 盘全部字节，均通过。脚本和机读结果在 `evidence/m0-audit-20261025-0e5600e/`，历史包未修改。

| 任务 | 已通过证据 | 当前候选的覆盖与缺项 |
| --- | --- | --- |
| T01 | 两种 profile 全新链接、独立 ELF、工具链 / 依赖隔离与宿主失败检查；原始包 t01-workspace-20261025-e924ee1 | T05 的 49 项 Rust 测试及 dev / release 构建继承并扩展这些检查；尚缺从干净导出源码重放的收口记录 |
| T02 | 原始包 t02-boot-20261025-5b64eac 中同镜像十次全新 VARS 启动及四类故障 | T05 候选只有一次默认只读启动；旧候选的十次启动及故障不能直接当作当前候选复验 |
| T03 | 原始包 t03-platform-20261025-63e2193 中内存 / PCI / HAL、十次启动及三类注入；当前宿主测试覆盖分配与 DMA 状态机 | T05 正常路径和 T04 真实 DMA 回归通过；三类独立 T03 故障未在当前候选重跑 |
| T04 | 原始包 t04-storage-20261025-a37b3ef；T05 包中七个存储用例回归、同盘读回与设备停止 / 隔离记录 | 当前七用例通过；本轮额外独立比较四张 DATA 盘，目标内容及所有非目标字节相符 |
| T05 | t05-fat-20261025-4bacb57 中七用例、12 文件独立比对、mtools / fsck、名称与写回失败证据 | 当前文件持久化可行性通过；正常电源流程和正式文件服务分别属于 T12、T08 |

表中历史包均在 evidence/ 下；原始执行目录、配置、哈希及失败说明见第 2.10–2.14 节。历史阶段通过与最新候选补验是两个状态，不能因已有历史成功省略受影响回归。

| 验收 | 本次结论 | 依据与边界 |
| --- | --- | --- |
| AT01 / FR01、FR12 | 部分覆盖 | 当前默认启动保留内存图与 framebuffer 事实；缺同一当前镜像连续十次全新 VARS 启动和四类 T02 故障回归 |
| AT02 / FR02、FR11、FR12 | 通过，限固定 M0 平台 | 预置 seed、跨扇区 / UTF-8 文件、完整 flush、同盘只读重开及退出后独立工具路径 / 长度 / 字节一致；cache=writeback、aio=threads、snapshot=off。宿主终止后重开，不是 guest 正常 reboot / shutdown |
| AT03 / FR04、FR11 | 通过，限固定 M0 平台 | 宿主覆盖块范围 / 溢出 / 对齐；真实 guest 六项分区边界与只读拒绝均 submitted=0，未对齐读改写和独立全盘期望一致；正常路径确认 reset / bus master=0 后释放；真实请求发布后的超时注入保留 3 shares / 2 allocations，release_rejected=1、allocation_rejected=1、reused=0，代码在原借用栈内 halt |
| AT23 / FR12 | M0 范围部分覆盖；完整项留 M5 | 锁定工具、离线命令、超时 / 失败码、产物与源码关联、许可来源、独立校验及验收器坏结果拒绝测试已有证据；缺干净源码目录重放当前构建 / 测试与最新候选 VM 收口记录。demo / 安装尚未实现，不计通过；远端 Linux CI 未运行 |
| M0 | 部分覆盖，尚未收口 | 真实存储闭环和固定候选组合已有证据；待 AT01、AT23 的 M0 缺项及 T03 独立故障回归补齐 |

AT03 的超时实验隐藏 used 完成观察，真实请求已提交；它证明可能仍有 DMA 时不释放缓冲区，不声称设备一定仍在 DMA 或已停止。此结论来自本轮对正式 AT03 条款、当前日志、独立字节及所有权代码的复核，更新第 2.14 节结束时尚未统一验收的状态，不改写历史记录。T12 前置为 T06 / T08 / T10，正常电源验收不作为 M0 的额外前置；AT05 / AT14 仍未执行。

**必要补验方案（本轮未执行）：**

1. 从 `0e5600e` 导出独立干净源码目录，核对跟踪文件清单；只复用已授权且哈希匹配的 Cargo 缓存、Limine 资产及工具镜像。运行既有 `check`、`test --host`、dev / release `--fresh`，保留实际命令 / 退出码 / ELF / 源码摘要。重放既有坏串口、提前释放及错误成功拒绝测试，并对独立文件比较的副本改动一个字节，记录原件通过、坏副本拒绝；不修改生产断言或历史材料。缺缓存或身份漂移立即停止，不下载依赖。
2. 必须补齐的 VM 覆盖是十次正常启动、四类 T02 和三类 T03 故障，共 17 次。当前统一入口没有只跑这些组的选项；推荐直接从该干净目录执行已有 `test --vm` 一次，连同已通过的 T04 / T05 取得最终验收器下的连续编排证据。它共 31 次启动、22 张引导 / 源盘加 10 张 DATA 副本；这是现有入口的执行方案，不把“一次全套成功”新增为所有阶段的普遍硬门槛，也不为本轮另造测试入口。
3. 新盘独立验证 GPT / FAT、文件路径 / 长度 / 字节、DATA 外边界、正常 / boot-test ELF 与构建候选关系；在每个 guest 退出后读盘，保留错误注入的脏卷与部分修改事实。归档来源清单、哈希、步骤与资源清理报告；若源代码发生变化，重新界定候选及受影响检查，不能继续拼接旧结果。

建议资源申请为**新增最多 32 张 1 GiB 稀疏 raw、31 次 QEMU 启动、盘及分区材料实际分配合计不超过 1 GiB**，不包含失败后额外重试；源码 / 构建 / 日志另预留最多 2 GiB。固定 QEMU 11.1.2 / pc-q35-11.1 / TCG / qemu64，串行 1 vCPU / 512 MiB；复用既有 Debian 工具容器，无网络和 GUI。预计 10–15 分钟，guest 每次 60 秒上限，构建 / 工具命令按既有 120 秒子进程上限；45 分钟总预算或资源上限触及即停止并保留失败，另报差异。结束回收本次 QEMU 进程组及临时容器，源码导出、盘、VARS、日志和证据保留在任务专用忽略目录，不清理旧资源。用户要求新增 VM 资源先确认，此段仅为具体方案，不是已获运行授权。

固定候选继续使用第 2.14 节的工具、依赖、镜像布局、flush 与名称语义；本轮不变更依赖、格式或兼容范围。原创许可证选择与发行材料审查仍待后续处理，本次结论限本地可行性验证，不宣称分发就绪；Linux Actions、GUI、安装、正常电源和真机证据均不能由本轮替代。

### 2.16 M0 干净候选补验与本地收口

2026-10-25，用户明确要求提交工作区更改并按第 2.15 节额度继续。先提交四份核对文档为 `87d099d docs(m0): 汇总阶段证据与收口补验方案`，未推送；该提交相对 `0e5600e` 只有文档变化。随后使用本地独立克隆 `/private/tmp/radishroot-m0-replay-20261025-87d099d/source` 验证完整候选 `87d099d2140aafe2c44c21d588f96868e4d37a7b`，保留原仓库和全部旧盘。独立目录避开原仓库的上层 Cargo 配置；没有创建产品分支、改动产品代码、更新依赖或进入 T06。

**干净输入：**118 个正式文件逐项对照候选 Git blob 及执行位，开始时没有 target/，运行前后跟踪文件均无变化。仅复制已校验的三项 Limine 资产，复用现有 Cargo 缓存与固定 Debian 工具镜像；30 份 registry 归档摘要符合 Cargo.lock，解包文件逐字节符合归档，fatfs 跟踪源码符合固定 Git commit。构建均使用锁定 / 离线入口，未下载工具或依赖，未修改全局配置。

| 补验层 | 实际结果 |
| --- | --- |
| 本地 Rust / T01 | 干净目录的 check、test --host、dev / release --fresh 四入口成功；fmt、宿主 / 裸机检查和严格 clippy、21 项 xtask + 28 项 kernel lib 测试通过。没有额外重跑 ci-rust.py 聚合入口；这里记录的是其四个实际子入口 |
| 独立 ELF | dev 7022984 字节，SHA-256 `63173ea70afc896f7ba557621ed5e32f3658cfd5abffbd56ce458bf98d1f51b5`；release 178992 字节，SHA-256 `e227730071d636cd247e84a08fbc5e3aabb62d364988a655e24f38c8808d037b`。Python header / symbol / map 与 file / shasum 一致；ELF64 x86_64 ET_EXEC、RX / R / RW、无动态段 / RWX。release 与 T05 相同；dev 按本次独立身份记录，不承诺位级可复现 |
| AT01 / T02 | 同一正常 release 镜像连续十次启动，均从独立新 VARS 进入内核；内存图、framebuffer 与保留区事实独立核算通过。四类 T02 故障得到预期串口原因并停止，无成功终态 |
| T03 回归 | 三类独立故障 MEM_RANGE、PCI_CAPABILITY、DMA_IN_FLIGHT 全部通过；正常路径页数、可用区、内存读写、PCI / BAR 与 HAL 状态复验通过 |
| AT03 / T04 | 七用例通过；边界 / 只读拒绝 submitted=0，跨扇区读改写及同盘读回一致。独立 Python 逐字节核对四张 DATA 副本，目标内容与 GPT 注入符合独立期望，所有其他字节不变；正常停止后释放，超时仍保留 3 shares / 2 allocations、拒绝释放与复用 |
| AT02 / T05 | 七用例通过；写入 11 文件共 1055220 字节，含预置文件在内共 12 文件由 guest、mtools 及独立 Python 比较路径 / 长度 / 原始字节。正常写入与同盘重开摘要一致，最终设备 flush 有真实完成证据；六张 DATA 副本分区外字节不变 |
| 写回失败 | 文件目录项 / FSInfo / 最终设备 flush 故障均保留失败与首错；两项脏卷的 fsck -n 返回 1，其他五次独立检查返回 0。最后设备 flush 失败时即使文件可读仍为 persistence=unconfirmed，不改记成功 |
| 整套编排 | 现有 test --vm 一次返回 0：10 普通 + 4 T02 + 3 T03 + 7 T04 + 7 T05，共 31 次，实际约 278 秒，没有 VM 失败重试。全部故障镜像使用同一 boot-test ELF，SHA-256 `7eca17f7a30b6855ef2ad5f3ac6c40242c5541fa190656f3fb867d0c12d71440`，与 T05 相同 |
| 独立镜像 / 配置 | 22 张引导 / 源盘逐盘核对主备 GPT、FAT、每盘 37 个 ESP 文件及整盘摘要；31 组实际 QEMU 参数符合固定平台、cache=writeback / aio=threads / snapshot=off、无网络 / GUI。十次普通启动使用同一只读镜像，每次复制已核对的固件 VARS 模板到新目录 |
| AT23 的 M0 范围 | 干净源码、固定缓存、构建 / 测试重放、候选 / 产物 / 来源关联、独立复核通过。既有坏串口 / 提前释放 / 错误成功拒绝测试通过；另复制实际提取的 4099 字节文件，在偏移 1023 改一字节，独立比较原件返回 0、坏副本返回 1，原件保持不变 |
| 资源与退出 | 新增 32 张 1 GiB raw，逻辑合计 32 GiB，raw 实际分配 98582528 字节；51 份稀疏分区材料实际分配 134840320 字节，两者合计 233422848 字节，低于 1 GiB。源码 / 构建 / 日志及归档时证据约 686067712 字节，低于 2 GiB；运行器监测数量、空间和 45 分钟总预算，归档时累计约 680 秒。309 个记录 PID、35 个唯一容器名均无残留，旧 86 张盘保留 |

实际执行目录均在上述独立克隆的 target/ 下：check 为 `xtask-55593-1792922508097693000-0`，host-test 为 `xtask-56183-1792922515081428000-0`，dev 为 `xtask-56496-1792922519263144000-0`，release 为 `xtask-56963-1792922525534930000-0`，完整 VM 为 `xtask-57713-1792922573231615000-0`。小型源码 / 日志 / ELF / 独立脚本 / 机读报告及 SHA256SUMS 归档在 `evidence/m0-replay-20261025-87d099d/`；大盘、VARS、完整构建与分区材料保留在独立克隆中，没有重复复制或删除。

环境拒绝分别保留：提交时沙盒拒绝 index.lock、镜像预检拒绝 Docker socket、退出核对拒绝 ps，均取得同范围最小权限后完成。临时目录中的 shell 默认 Python 是 `/usr/bin/python3` 3.9.6，仓库检查在入口明确拒绝；改用已安装的 `/Users/luobo/.local/share/mise/installs/python/latest/bin/python3` 3.14.5 后，118 文件治理检查通过。没有修改检查器、安装 Python 或把环境拒绝记成产品通过。

**结论：**固定平台的 AT01、AT02、AT03 与 AT23 的 M0 已实现范围通过，T01–T05 依赖组合、真实存储及干净候选重放满足 M0 本地退出门槛。完整 AT23 留 M5；未运行远端 Linux Actions，未实现 / 验收正常电源、GUI、安装、真机或发行许可，不以本地收口代替这些证据。第 2.15 节缺项由本节关闭，历史报告保留原状态；本批结束于 M0，不进入 T06。

### 2.17 T06 异常、时钟与事件循环验收

2026-10-25，用户要求先提交 T06 方案，再按方案实现，明确批准 x86_64 中断 ABI 特性及 48 次启动 / 51 张新盘、盘及分区材料 1.5 GiB、其他材料 2 GiB 的额度，新增其他依赖或超额先确认，暂不推送。先提交 `5a5275818a7cce3ab87d02e24dcc454084d6353c docs(t06): 明确运行时实施契约与验证方案`，随后实现。运行候选由此提交加 `candidate-manifest.json` 的 124 个文件内容共同确定，不能只用 HEAD 代表尚未提交的实现；验收后仅更新正式文档及 Serial 的安全前提注释，剔除该注释后运行时代码与候选一致，未改变可执行逻辑。

**固定实现：**沿用 QEMU 11.1.2 / pc-q35-11.1 / TCG / qemu64、1 vCPU / 512 MiB、无 GUI / 网络及既有 Debian 工具镜像。只为既有 x86_64 0.15.5 开启 abi_x86_interrupt；nightly-2026-10-13、Cargo.lock 与包版本不变。30 个 registry 归档及解包源码、fatfs 固定 Git 源码再次独立核对，无新包、下载或安装。

内核先安装早期异常 IDT，再经 T03 内存初始化建立 HPET、GDT / TSS / 最终 IDT；double fault 使用独立 16 KiB 静态 IST 和 4 KiB guard。HPET 由有界 ACPI RSDP / XSDT / HPET 表校验后通过共享 MMIO 映射器建立 UC 映射；实测 64 位主计数器 period=10000000 fs。PIC 重映射、仅开放 IRQ0，PIT divisor=11932 负责约 100 Hz 唤醒；不启用 HPET comparator / legacy replacement，显式关闭并读回本地 APIC enable 位。IRQ 只更新计数 / pending 和 EOI；主循环消费合并唤醒与 64 项 FIFO，每轮普通事件上限 16。帧 / 堆分别报告 total / tracked / allocated 与未知范围，不把固定堆重复计入帧总数。

默认只读存储探测后进入持续循环；100 次实际唤醒后发布 T06 READY，宿主不在 T04 READY 提前结束。请求采用 2 秒时限、复位 100 毫秒，同时保留次数保险并分别报告 Deadline / PollBudgetExhausted / Clock；已提交请求失败仍原地保留 DMA 与原始借用缓冲。致命诊断不取普通锁、不分配、不 unwind，总串口字节及每字节发送轮询有界。T02–T05 独立用例仍保留各自终态。

| 验证层 | 本轮事实 |
| --- | --- |
| 宿主规则 | `target/xtask-83738-1792926487569177000-0` 的 test --host 通过 24 项 xtask + 37 项内核测试；覆盖 ACPI 表边界、时钟 / 等待、FIFO、计量、终态与坏输出拒绝。该轮早于最后 PIC 路由修正及验收器 APIC 字段补充，未重跑；后两项由最终 check / VM 验证 |
| 最终静态检查 | `target/xtask-88709-1792926960747939000-0` 的 check 成功，包括格式、宿主 / 裸机检查与严格 clippy；没有放宽检查或删除失败断言 |
| 最终链接 | dev 全新目录 `target/xtask-95939-1792927441790372000-0`；release / boot-test 在最终 VM 目录独立全新构建。三份 ELF 均经独立结构、入口、段权限、静态链接及 map 核验 |
| 整套 VM | `target/xtask-89574-1792927039413464000-0` 的 test --vm 返回 0，约 360.826 秒；10 正常 + 4 T02 + 3 T03 + 7 T04 + 7 T05 + 8 T06，共 39 次；10 次正常使用同一 release 镜像且每次新 VARS |
| T06 真实行为 | 100 次 IRQ / 主循环进展、IF=0 时 HPET 仍推进；真实 page fault 向量 14 / CR2 / 故障 RIP，真实 double fault 向量 8 / 独立 IST，实际 2 MiB 分配拒绝；65 入队保留 64 / 拒绝 1；非法名称后合法事件继续且设备请求为 0 |
| T06 失败边界 | boot-test 停止真实 HPET 后有限读取报告 CLOCK_STALLED；hpet=off 明确 HPET_MISSING；提交真实只读块请求并隐藏完成观察，2 秒时限先触发，三项 share 和活动 DMA 保留，释放 / 复用拒绝。该注入不声称设备发生物理延迟 |
| 独立证据 | Python 独立核对 39 串口及 QEMU 配置；故障 RIP / IST 与实际 ELF 符号匹配。30 张引导 / 源盘的 GPT、FAT、各 37 个 ESP 文件与摘要通过；4 张 T04 DATA 全盘符合独立补丁期望，6 张 T05 DATA 分区外不变、12 文件与 mtools 的名称 / 长度 / 字节一致；T06 timeout DATA 全盘不变 |
| 负对照 | 从实际正常、page fault、double fault、overflow、clock stalled、invalid input、timeout、missing HPET 日志各制一份损坏副本，独立验收器对原件返回 0、坏副本返回 1，原件保持不变 |

最终 ELF SHA-256：dev `a25e15f4dcc67ffe0563f9d26c2686ba373485fc71f5081e2598212957e16e96`（7739632 字节）；release `19c444cadbf3a4b85595e549ab98317a5fa4c711e4955fb062dcaaa8ed923e99`（385056 字节）；boot-test `b85846d4e4477745cd5ed3cae8f0ec1bd2ffe234572aa3dd66f2b56edc3c7ad0`（516000 字节）。不以 dev / release 差异推断位级可复现。

**失败与修复：**定向组首次尝试在 `target/xtask-85460-1792926601464696000-0` 的第一个正常用例失败：HPET 和只读存储通过，但 IRQ tick 不推进，按时限报告 `DEADLINE stage=irq-progress`。核对 PIC 状态及固件继承的本地 APIC 状态后，为已选定的单核 PIC 模式显式清除 IA32_APIC_BASE enable 位并读回验证，拒绝 x2APIC；没有放宽等待或成功条件。修正后十次正常与全部独立用例通过。为保持额度，没有再跑完整九例定向组，而在最终全套中覆盖全部九类 T06；累计为一次失败加 39 次成功，共 40 次启动。沙盒中另一次执行在 Docker 前置阶段被拒绝，未创建盘或启动 guest；同目标取得最小权限后继续。构建期间编译 / clippy 失败及修复输出同样保留。

**资源与留存：**新增 42 张 1 GiB raw（逻辑 45097156608 字节），raw 实际分配 121176064 字节；69 份稀疏 FAT 分区材料实际分配 184008704 字节，合计 305184768 字节（约 291 MiB），低于 1.5 GiB。其他源码 / 构建 / 日志 / 证据归档时 2091692032 字节（约 1995 MiB），低于 2 GiB；统计包含失败构建目录，扣除共享 target/debug 中修改时间早于本次提交且本轮未改写的既有缓存 281092096 字节，清单单独保存，修改过的共享文件按整文件分配计入。监督脚本累计命令执行约 436.525 秒，未触及 60 分钟总执行停止线；独立读盘与归档另记。529 个记录 PID、44 个唯一容器名确认无残留；旧 118 张盘的大小 / 修改时间未变，本次全部盘、VARS、成功与失败材料保留。

小型证据目录为 `evidence/t06-runtime-20261025-5a52758/`：包含初始失败与最终候选两份源码清单 / 副本、运行监督报告、1234 份小型日志 / 元数据复制、三份 ELF / map、独立时钟 / 异常 / 磁盘 / 依赖核验、负对照、清理报告及 SHA256SUMS。大盘与完整构建留对应 target 目录，不复制进证据或提交。证据归档时 1564 条摘要逐项复核，验收后文档及注释差异另存收尾记录，不改写运行候选。

**结论边界：**T06 / AT04 在固定平台本地通过，旧 T02–T05 全套回归及独立存储证据保持通过。未进入 T07，不包含图形、正式 FileService / shell、长任务 UI 响应性、正常电源、安装、真机、远端 Linux Actions 或完整 AT23。本轮实现与结果文档随后提交为 6a6616e，未推送；该提交不改变本节运行候选的内容身份。M0 已有证据保留，任务状态与下一步只在 current 维护。

### 2.18 T07 图形、输入与窗口验收

2026-10-29（Asia/Shanghai），基于 `e1b72f4798744e994b24d6c72fa9f65bebf4a89a` 的未提交工作树实施 T07。冻结运行候选为 `evidence/t07-runtime-20261029-e1b72f4/candidates/final-runtime/` 的 190 文件副本，清单 SHA-256 为 `e0591c4d94fb952b8dcec6c5b8a8945be289cd403123f5238d326c976c476073`。验收后仅同步文档、两份仅宿主许可的复制格式和忽略目录证据，未改运行逻辑；不把候选称为干净提交。

**实现与依赖：**共享 kernel lib 包含 Surface / Format / DrawTarget、类型化输入及校验页；裸机侧保留已验证 framebuffer 描述，复用映射并检查可写地址，专用页面所有者管理规范 RGB 后台及前后哨兵，逐字节 volatile present 不写 pitch padding。1024×768 像素 3145728 字节，实际分配 770 页 / 3153920 字节，堆仍为 1 MiB；真实 800×600 另验。i8042 Set 2 / 三字节鼠标初始化、ACK / RESEND / 超时与 IRQ 队列有界；丢失区间丢弃，释放修饰键 / 按钮状态，最多一次重初始化，失败输入离线。常规 release 不接受 boot-test 注入。

引入四个批准直接版本及用户另行批准的可选直接 sdl2 0.38.0；新增 46 个 registry 包，原有包版本、来源、摘要与依赖关系保持不变。包体 15349696 字节；9 个内核闭包包及字形声明进入 ESP，37 个仅宿主闭包包不进入裸机。具体来源、精确版本、MIT / Zlib / 字形声明及复制格式说明见[许可与来源](../governance/licensing-and-sources.md#t07-图形输入与宿主依赖)。本机 SDL 兼容层 / SDL3 未安装或升级，GUI 只设置子进程链接参数。

| 验证层 | 实际结果与证据 |
| --- | --- |
| 静态 / 宿主 | 最终 check（fmt、宿主 / 裸机 check、严格 clippy）通过，`target/xtask-9198-1793275130479431000-0/`。74 项宿主测试通过：26 xtask、48 kernel，`target/xtask-10038-1793275141015138000-0/`；host-runner 无单独空占位测试，复用共享行为测试并执行真实画面比较 |
| 链接 / 依赖 | dev 全新链接目录 `target/xtask-9197-1793275149438726000-0/`；最终 VM 的 release 与 boot-test 也各自全新构建。Python 独立 ELF 结构、入口符号、LLD map 与 system file 核对通过；完整 `--all-features` metadata 核对 80 包（3 本地、76 registry、固定 fatfs Git），默认 metadata 只含 66 包，不能拿它否定可选 GUI 锁闭包 |
| 最终自动 VM | `target/xtask-11255-1793275199553979000-0/` 一次成功，约 470 秒；10 正常 + 4 T02 + 3 T03 + 7 T04 + 7 T05 + 8 T06 + 8 T07，共 47 次。正常首例完成 Shift / Caps / Ctrl / Alt、Tab / Enter、四边夹取、点击、128 字节拒绝和清空后新输入；其余正常覆盖首帧与静止。T07 独立用例验证 800×600、分配 / 描述拒绝、PS/2 超时、损坏流 / 真队列溢出恢复、裁剪及 100 次重画 |
| 独立磁盘 / 串口 | Python 独立复核 47 串口，异常 RIP / IST 对应实际 ELF；38 张引导 / 源盘的主备 GPT、FAT、各 47 个 ESP 文件和摘要通过。4 张 T04 DATA 全盘符合独立补丁预期；6 张 T05 DATA 分区外不变、12 文件名称 / 长度 / 字节符合独立合成预期与 mtools；1 张 T06 timeout DATA 全盘不变 |
| 独立屏幕 / 负对照 | 全套 27 张实际 PPM，通过独立角点、色块、BDF 字形行、裁剪和指针像素断言，并逐字节匹配同状态宿主画面。50 份坏串口副本（缺释放 / reset、伪造 / 重复 READY）被验收器拒绝；每个有屏幕用例的实际指针像素损坏也被拒绝。静止帧不持续增加，计量稳定，仍不宣称完整 AT18 |
| SDL 窗口 | `target/xtask-95879-1793274217428798000-0/`：实际 a / Shift+A、Tab / Enter、Esc 清空后 b、相对指针与左键释放，最终关闭窗口。私有应用包便于窗口工具识别，未安装到系统。该成功窗口 392.454 秒，连同早期窗口共 472.156 秒，低于 600 秒 |
| Cocoa 窗口 | `target/xtask-20770-1793275731172649000-0/`，216.053 秒。复用固定 QEMU 的逐字节相同私有应用副本与固定固件路径，未修改 QEMU；QMP 仅取屏幕，输入来自真实窗口。普通键 / Tab / Esc 由窗口工具操作；工具的鼠标动作未进入 guest 后由项目所有者实际操作补验，124 帧、17 次键盘释放、左键按下 / 释放各 1、激活 4，指针从 512,384 移到 259,346，未丢事件。两张实际 PPM 独立断言及宿主比较通过，满足条件后自动结束 VM |

ELF SHA-256：dev `5f814811b8ebe7474e04706042f2a4c69453114c1e04da5af0962d7db831d9b1`；release `c285fe6cf30c71327d7b40e17591ef69ff38049c12220482d03e84ef345a586b`；boot-test `04a28b839aefb9b318cda7cde79c3af669ef9f944a136b99b4b482d0804a8f3f`。对应报告为 `dev-elf.json`、`release-elf.json`、`boot-test-elf.json`。

**失败与修正：**初始九例定向组在第 5 次启动的 PS/2 超时注入处失败：隐藏 ACK 后仍把同事务 BAT 当普通回复，得到意外回复而非超时。修正测试观察为隔离已隐藏 ACK 的整段回复，保持真实命令发送和原始时限。随后定向组的损坏输入恢复成功，但溢出用例只收到 193 字节，未填满 256 项队列；改为两个完整按键一批，等待真实 raw 接收计数前进。下一次发现读取半条串口记录，修正为只解析换行完整的记录。最终单例溢出通过，所有九类在最终 47 次套件中通过；不能声称独立九例分组另行完整通过。定向累计 9 次（6 成功、3 失败），失败日志和源码快照均保留。未减小软件队列、放宽成功条件或增加重试预算。

SDL 沙盒尝试报告无显示器，申请同一已授权目标的最小沙盒外权限后可用；早期未带应用身份的窗口退出后，用私有应用包完成交互。Cocoa 的工具合成 Shift 组合未产生 guest Shift，工具合成鼠标也未产生移动 / 按钮事件，不能把它们记为成功；实际鼠标由所有者补齐。窗口检查不声称逐项人工重放全部修饰键（完整 QMP 链路已覆盖），SDL FocusLost 分支有实现和共享 reset 测试，本次窗口会话未单独演练失焦。

**资源与收尾：**累计 57 次 VM（9 定向尝试 + 47 最终 + 1 Cocoa）与 59 张新增 1 GiB 稀疏 raw，额度正好用满。raw 实际分配 158531584 字节；含 103 份 FAT 分区材料共 432422912 字节，约 412 MiB，低于 2 GiB。其他修改 / 新增缓存、构建、源码及证据收尾约 3.3 GiB，低于 4 GiB；精确最终值见 `resource-audit.json`。xtask 已记录自动子进程 680.595 秒、GUI 688.209 秒；独立脚本与早期直接依赖探针另计，整体验证未接近 60 分钟自动 / 80 分钟总上限。782 个记录 PID、任务容器及私有 socket 已只读核对无残留；不凭历史 PID 杀进程，不清理其他任务资源。盘、VARS、缓存、成功和失败证据全部保留。

**结论边界：**T07 及 AT07 的基础显示 / 输入子项在固定本地平台通过，既有 T02–T06 回归保持通过；AT07 整体、M1 工作流、正式文件服务、终端、双面板、正常电源、安装、真机、远端 Linux Actions 与完整 AT23 均不在本批完成声明内。运行产物和独立脚本位于 `evidence/t07-runtime-20261029-e1b72f4/`，实际目录见本节和机读报告；PNG 预览由真实 Cocoa 交互后的 PPM 无损转码，非设计稿。当前 Git 与下一步统一由 current 维护。

### 2.19 旧测试盘清理

2026-10-29 按所有者要求，在 T07 本地验收后清理 10 组已被后续完整回归覆盖的 T02–T06 成功运行材料。仅删除 `target/xtask-*` 内清单列出的 103 张 `disk.raw` 和 170 份 `data.fat` / `esp.fat`，共 273 个普通文件。逻辑容量 207402584064 字节，删除前实际分配合计 **699531264 字节（约 667 MiB）**；这是文件分配量，不把逻辑容量或 APFS 卷可用空间变化当成实际回收值。

删除前核对每组 `steps.txt` 的成功终态及 evidence 中的归档副本，逐路径确认解析结果、普通文件类型、inode、大小和修改时间，并检查无已打开文件描述符。删除后确认清单文件全部不存在，另外 231 份 target 盘 / 分区材料的大小、修改时间和 inode 未变。精确路径、原分配量、运行记录摘要及结果见忽略目录 `evidence/disk-cleanup-20261029/manifest.json` 与 `result.json`。

T07 全部盘、独立 M0 重放、失败运行、T01 工具验证盘、固件 VARS、配置、源码、日志和独立报告继续保留；未清理依赖、构建缓存或其他项目。前面各节“全部保留”为验收当时快照，本节更新旧成功盘的当前留存状态。已删盘不能再直接读回，历史报告仍是当时验证记录；如需复验须按历史源码及输入重新生成并取得新的 VM 资源授权，不能恢复原始运行现场。

### 2.20 T08 共享文件服务验收

2026-10-29 从 `dev / 0aa54c1` 的干净工作区接续 T08，无新增依赖、下载、lockfile、工具链或系统配置变化。已实现 FileEntry / FileRef / VolumeInfo / OperationRecord / SystemError / ChangeEvent，以及共用 list / read / create-text 服务。真实 FatBackend 每请求独立挂载，只通过已验证 DATA Partition 操作唯一设备；宿主替身仅 cfg(test)。正式契约见 [T08](../mvp-plan.md#t08-实施契约与验证方案)。

默认启动把 T04 探测后的活动 Driver 交给真实服务，读取 DATA 根目录后保留实例并进入 T06 / T07 循环。`RR:T04:LIVE owner=file-service` 表示所有权交接，不再假报设备已停止；独立存储用例仍验证停止与 DMA 释放。每次运行由宿主 OS 随机源提供非零 128 位 boot_id，经 QEMU fw_cfg 有界读取，与 GPT GUID / 卷代次一起拒绝旧引用。当前仅覆盖固定 q35 平台，缺失身份明确失败。

| 验证层 | 实际结果与材料 |
| --- | --- |
| 静态与宿主 | fmt、check、严格 clippy 通过；85 项宿主测试通过（28 xtask、57 kernel）。最后对新增 payload 断言按 clippy 改用固定数组切片后，重新通过两项服务验收器测试、xtask clippy 与 fmt；未改变运行代码 |
| ELF / 依赖 | dev、release、boot-test 全新链接及独立 ELF / map / 符号核对通过；80 个包的元数据与 lockfile 一致，无新增依赖。固定候选源码及摘要保存在证据目录 |
| T08 真实服务 | 七例通过：创建 / 同盘只读重开、只读拒绝、FileSync / VolumeSync / DeviceFlush 注入失败、损坏 FAT。创建 UTF-8 文件并读回 1710 字节；拒绝路径、名称冲突与旧引用后，合法读取仍可继续。21 份删除停止记录、重复 READY 或替换启动身份的坏串口副本被拒绝 |
| T05 回归 | 七例独立 FAT 回归通过，包含原有 12 文件、大小写 / 短名别名 / Unicode 名称、文件 / 卷写回失败与真实 unsupported flush 响应；不把 T08 的适配器拒绝注入与此设备响应混称 |
| 默认图形 / 服务 | 一次默认启动通过，真实 DATA 查询为空、只读、代次 0，服务 Ready 后原有循环继续。1024×768 首帧独立像素 / 同状态宿主比较和静止两次观测通过；本批无 GUI 或完整输入重验 |
| 独立磁盘 | mtools / dosfstools 检查内容与失败状态；另用 Python 标准库核对 17 张引导 / 源盘的双 GPT CRC、47 项 ESP 文件和空 DATA，12 张数据副本的精确内容 / DATA 外不变、只读盘不变；损坏 BPB 明确拒绝。15 次最终运行的 boot_id 非零且互不重复 |

文件写回失败留下零长 `failed.txt`，卷写回失败留下完整负载但保留脏标记，最终设备 flush 失败也记录持久化未确认。Python 独立读取对 FileSync / VolumeSync 两类失败盘要求主 BPB 的 dirty 位为 1、备份为 0，其余字节完全一致；正常盘和最终 flush 盘仍要求主备完全相同。不修复失败盘，不把可读内容升级为操作成功。

宿主真实 FAT 测试还覆盖分页、offset / EOF、名称别名、只读零写入、历史淘汰、ID 耗尽、不同启动 / 卷 / 代次引用拒绝及每阶段失败。满卷测试在此几何下先触及既有 100000 次 Stream 操作上限，保留 ResourceLimit / 原始 Budget 并离线；没有伪称底层已确认 NoSpace。长任务切片和完整响应性留后续任务。

**失败与修复：**首次真实运行的 guest 创建 / 读回已成功，但宿主验收器把 30 字节 × 57 的期望错误写为 1653，导致一次失败；修正为独立计算的 1710，补 payload 回归及更严格的阶段 / 记录验证后，完整七例通过。失败目录 `target/xtask-47203-1793278936283577000-0/` 保留。独立 Python 初稿误沿用 T05 的三条摘要数量及正常卷主备完全相同假设；按 T08 每例前后各取摘要的四条事实和已定义失败脏标记，改成逐类精确检查，不放宽正常盘要求。

**运行定位：**T08 最终七例在 `target/xtask-49250-1793279130186532000-0/`，T05 回归在 `target/xtask-52646-1793279281738921000-0/`，默认启动在 `target/xtask-55739-1793279562035508000-0/`；静态检查在 `target/xtask-46319-1793278880711115000-0/`，最终宿主组在 `target/xtask-57134-1793279597289193000-0/`，dev 全新链接在 `target/xtask-51219-1793279194753345000-0/`。忽略目录 `evidence/t08-service-20261029-0aa54c1/` 保存源码候选、三个 ELF 报告、独立脚本 / 读盘报告、运行摘要和资源清点。

**资源与边界：**批准 24 次无窗口 VM / 36 张 raw、盘及分区实际分配 1.5 GiB、其他产物 3 GiB、自动执行 45 分钟。实际 16 次启动（含首次失败）、32 张 raw 和 51 份 FAT 分区，盘及分区共 290439168 字节（约 277 MiB）；其他材料低于 3 GiB，记录子进程耗时约 335 秒，精确口径与最终数值见 resource-audit.json。已关闭全部本任务进程 / 容器与私有 socket；保留盘、VARS、构建缓存、成功 / 失败证据。不沿用 T07 额度，不把剩余额度扩张到后续任务。

本批没有运行新增后的 54 次全套、远端 Linux Actions、真机、GUI、完整 AT06 / AT07 / M1、正常关机 / 重启、安装或断电恢复。可运行的服务和默认图形入口已具备，终端及双面板尚待 T09 / T10；当前 Git 与下一步以 current 为准。

### 2.21 T09 最小终端与操作记录验收

2026-10-29，按所有者“提交工作区后继续下一步”指令，先将 T08 提交为 `716c177`，提交后工作区干净、dev 相对本地 origin/dev 为 2 ahead / 0 behind（未 fetch），随后接续 T09。没有推送或远端修改。T09 无新增依赖、下载、lockfile 或系统配置变化；正式契约见 [T09](../mvp-plan.md#t09-实施契约与验证方案)。

新增 no_std + alloc 的内置命令解析、有限行编辑器、UART 解码与显式 JSON 结果投影。六个命令只调用 T08 的唯一 FileService，命令编号与文件操作编号分开；operations / explain 读取原操作快照，不产生替代记录。默认循环保留真实服务并接入非阻塞串口，图形仍为 T07 校验页，未提前加入双面板。UART 输出中的文件文本经转义，不会伪造新的验收帧；私有 Unix socket 使用权限 0700 目录，无 TCP 监听。

| 验证层 | 实际结果与范围 |
| --- | --- |
| 静态与宿主 | fmt / check / 严格 clippy 通过；92 项宿主测试（28 xtask、64 kernel）通过。宿主覆盖引号 / 转义、错误参数零文件操作、Unicode 边界编辑、历史 / 容量、损坏输入丢弃与恢复、旧游标 / ID、缺失记录和原始副作用 |
| 宿主 / guest 等价 | 创建、名称冲突、读取及完整操作详情四组 JSON 逐字段一致；只归一化启动身份、卷身份与命令序号，操作序号、类型、内容、阶段、事件、错误来源和副作用必须一致。最后将比较用例改为复用已有 cfg(test) 真 FAT fixture 后定向通过；生产实现未再改变 |
| ELF / 依赖 | dev、release、boot-test 全新链接及独立 ELF / map / 符号核对通过；80 包元数据与锁定依赖一致。源码候选、三个 ELF 报告和清单位于证据目录 |
| T09 真实输入 | 七例共 46 条实际命令通过，宿主逐字等待确认；包括引号、光标 / Delete、上下历史恢复、UTF-8 文件、坏参数、越卷、缺失文件、损坏 UTF-8 整行拒绝、成功 / 冲突的同 ID explain、同盘重开、只读和三种写回失败、损坏 FAT。部分失败保持原始阶段与副作用，服务离线后查询仍明确拒绝 |
| T08 回归 / 默认启动 | T08 七例通过；默认真实服务 / 控制台初始化、T06 循环及 1024×768 图形首帧、同状态宿主像素和静止观测通过。本批没有 GUI、T07 完整交互或完整 61 次套件 |
| 独立磁盘 / 负对照 | mtools / dosfstools 读回后再用 Python 标准库核对 17 张引导 / 源盘的双 GPT / 47 个 ESP 文件 / 空 DATA、12 张 DATA 副本的精确内容、只读及分区外不变、失败盘精确 dirty 位；15 个 boot_id 非零且互异，42 份 T09 / T08 坏串口副本被拒绝 |

真实创建 `note one.txt` 的 15 字节包含引号和换行，`萝卜.txt` 的 12 字节 UTF-8 内容均独立读回；无 `forbidden.txt`、越卷目标或只读拒绝目标。FileSync 失败留下零长文件，VolumeSync / DeviceFlush 失败保留 16 字节负载但没有确认持久化，前两种失败主 BPB dirty 位与备份差异按固定预期核对，绝不当作创建成功。所有盘均为任务专用副本，guest 退出后才独立读取。

开发阶段修正了渲染测试中预期长度 21 / 实际 20 的算术错误及静态检查指出的代码问题，未改变正确性断言。首次跨后端对照发现宿主替身报告 `Contract(AlreadyExists)`、真实 FAT 报告 `Fat(AlreadyExists)`；未忽略原因字段，而是复用既有真实 FAT fixture 重新运行宿主对照，使错误来源也得到相同路径验证。原候选保留，最终测试变化仅在 cfg(test)。本批 15 次真实 VM 均通过，没有失败或重试启动。

**运行定位：**静态检查在 `target/xtask-70650-1793281383831658000-0/`，92 项宿主测试在 `target/xtask-71904-1793281475605255000-0/`，T09 七例在 `target/xtask-72137-1793281476599521000-0/`，T08 回归在 `target/xtask-75953-1793281682947544000-0/`，默认启动在 `target/xtask-78708-1793281810257010000-0/`，dev 全新链接在 `target/xtask-74978-1793281588018011000-0/`。忽略目录 `evidence/t09-shell-20261029-716c177/` 保留候选、host-equivalence、独立磁盘 / ELF 报告、原始输入、串口和资源审计。

**资源与留存：**单独批准 24 次无窗口 VM / 36 张 raw，盘及 FAT 分区实际分配 1.5 GiB、其他材料 3 GiB、自动执行 45 分钟。实际 15 次启动、29 张 raw、46 份 FAT 分区，盘材料 263880704 字节（约 252 MiB），其他材料低于 3 GiB；xtask 记录子进程约 267 秒，独立读盘约 12 秒。精确口径与最终值见 resource-audit.json；无安装、下载、GUI、宿主真实盘或全局配置操作。任务进程、容器和 QMP / console socket 均已关闭，盘、VARS、缓存和证据保留。

**未验证面：**图形终端、输出滚动、双面板、完整 AT06 / AT07 / M1、长请求响应性、正常电源、安装、真机、远端 CI 仍未验收。UART 物理错误标记通过有界处理分支及宿主输入错误契约检查，本批没有制造真实 UART overrun / parity 故障；Esc / Ctrl-C 与输入容量的完整组合在宿主验证，真实输入侧重点为编辑、历史、引号、Unicode 和损坏恢复。当前可执行入口和下一步由 current 维护。

2026-10-29 日终按所有者要求将 T09 提交为 `99aa8e2`，提交后工作区干净，dev 相对本地 origin/dev 为 3 ahead / 0 behind（未 fetch），未推送。运行候选仍按上述基线与冻结清单定位，不用提交后的文档变化重写原始证据；当日全部功能提交和文档复核见[开发日志](../devlogs/2026-10.md#2026-10-29日终提交回顾与文档收尾)。

### 2.22 T10 双面板工作台验收

2026-11-03，按所有者确认的接续计划实施 T10；基于 dev / `f01a426` 的未提交工作区，无新增依赖、下载、lockfile、工具链或持久格式变化。契约见 [T10](../mvp-plan.md#t10-实施契约与验证方案)，入口见[开发规范](standards.md#t10-双面板工作台入口)。证据目录为 `evidence/t10-workbench-20261103-f01a426/`，source-manifest / source.patch 及新增源文件副本关联运行时未提交的本地候选；随后提交为 `ad150b1`，未 push，也不是远端 CI 候选。

默认共享工作台取代输入校验页：真实 `/data` 分页、六命令图形终端、基本焦点、输出 / 详情滚动、单面板切换与同操作详情。T07 校验页完整路径保留为 `t07-input-check`；当前 `--graphics-only` 为默认工作台加九例 T07，完整 VM 套件为 65 次，均不据此推导本批跑过全部用例。

| 验证 | 本批事实与范围 |
| --- | --- |
| 静态 / 链接 | fmt / check / 严格 clippy、host-runner GUI 特性 clippy、dev / release ELF 链接通过；98 项宿主测试（28 xtask、70 kernel）通过 |
| 宿主状态 / FAT | 使用既有真实 FAT fixture 覆盖空目录、创建 / 冲突与同 ID 详情、游标过期、部分失败 / 离线、输入重置 / 溢出整行拒绝、历史淘汰和最小尺寸渲染；保留原始字节与显示限制 |
| 无窗口 QEMU | 22 次通过：默认工作台 3 次（一次完整图形命令 / 键鼠 / 详情交互）、T07 九例、T10 三例、T09 七例回归；未执行完整 65 次套件 |
| T10 可写图形 | 创建 `note.txt` 的 7 字节 `payload`，同名拒绝后内容未变；图形 cat 返回独立预期 hex。FileSync 适配器单次失败显示真实阶段、部分修改及未确认持久化，详情保持原 ID，后续查询明确离线 |
| 目录 / 独立磁盘 | seed + 200 个合成条目跨七页，末页 9 项；只读整盘摘要前后相同。可写成功盘和失败盘在 guest 停止后用 mtools / dosfstools 独立检查，失败文件为零长；DATA 外字节保持不变，不把失败盘可读当成功 |
| 像素证据 | 默认 / 只读分页按实际 `STEP` 记录及 boot_id 在同盘宿主服务回放并逐像素比较；另按独立 BDF 行、背景 / 指针像素检查，破坏实际指针像素副本被拒绝。可写案例只有独立像素、类型和磁盘结论，不宣称可写宿主像素回放 |
| Cocoa / SDL | 两次 Cocoa 中首次因 UI 工具无法绑定命令行窗口而停止，第二次任务内独立 bundle 下实际 help / 按键释放 / 鼠标释放及像素比较通过。三次 SDL 尝试：首次在事件循环前 signal 6，stderr 空，原因未知；后两次窗口正常关闭，最终窗口实际 help、Tab / Enter 翻页、5 字节草稿失焦清空有事件与画面证据 |

**失败与修正：**第一次 `--graphics-only` 的默认工作台已通过，但随后新增 `t07-input-check` 漏入制盘白名单，编排在创建该盘前拒绝；补齐后用选定九例入口全部通过，不伪称首次整个分组成功。静态检查指出的条件写法和 Rust 子模块可见性已修正。SDL 宿主指针从未知相对起点改为窗口绝对坐标映射；窗口输出采用每次唯一 bundle 身份，解决旧生成物的身份歧义。QEMU Cocoa 使用任务内逐字节副本，原件 / 副本 SHA-256 同值，显式 `-L` 指向既有固件目录，不改安装或全局配置。GUI 环境问题没有通过修改产品失败语义掩盖。

**运行定位：**T07 九例为 `target/xtask-22207-1793705206967193000-0/`；T10 三例为 `target/xtask-33073-1793705482684887000-0/`；T09 回归为 `target/xtask-56026-1793705557654405000-0/`；完整默认工作台交互保留在首次编排目录 `target/xtask-5144-1793705118943301000-0/` 的正常启动记录。最终无窗口默认为 `target/xtask-18973-1793706758971165000-0/`；Cocoa 成功为 `target/xtask-3492-1793706268176382000-0/`，SDL 最终为 `target/xtask-90652-1793706252612729000-0/`。最终宿主测试 / dev 链接分别为 `target/xtask-12786-1793706706363450000-0/`、`target/xtask-12785-1793706706364125000-0/`。精确源码、ELF、盘 / 帧和失败路径由证据清单定位，原始输出留在对应目录。

**资源与清理：**最初批准 24 次无窗口、2 次窗口 VM、2 次 SDL，随后单独追加 1 次 SDL；单次无窗口 60 秒、窗口 600 秒，40 张 1 GiB 稀疏 raw，盘及分区分配 2 GiB，验收其他产物 3 GiB，自动执行 60 分钟。实际 22 次无窗口、2 次窗口 VM、3 次 SDL；35 张 raw / 61 份 FAT 材料分配 289800192 字节（约 276 MiB）。清理准备阶段六个已完成且可重建的检查缓存约 1.44 GiB，保留日志和最终候选；保守当前整批其他产物约 2.29 GiB，其中验收阶段及其触及共享缓存约 1.99 GiB。子进程记录累计约 1466 秒，含窗口等待。准备阶段、验收阶段及缓存清理分别记账，不把 QEMU `--version` 计为 VM 启动。精确值及口径见 resource-audit.json；进程 / 容器 / socket 已关闭，盘、VARS、源码候选、截图及日志保留，无运行资源留待手动关闭。

**T10 收尾时的未验证面：**Cocoa 的自动化 `shift+a` / `Shift_L+a` 没有向 guest 提供可确认的 Shift 修饰事件，不能宣称物理修饰键补验通过，也没有据此推断底层原因。完整 AT06 / AT07 / M1、长文件响应、正常 sync / reboot / shutdown、安装、真机和远端 CI 仍无本批结论。默认盘仍只读，自动列表刷新当时留 T11；随后 T11 / T12 各按第 2.23 / 2.24 节接续，本节原运行证据不变。T10 后续本地提交为 ad150b1，无 push、PR、发布或部署。

### 2.23 T11 自动刷新与操作联动验收

2026-11-03，按所有者“提交工作区更改，继续推进下一步”接续；先将 T10 提交为 `ad150b1`，再基于该提交实现 T11。本批复用现有 FileService / ChangeEvent / Workbench / Shell，无新增依赖、下载、lockfile、工具链或持久格式变化。正式契约见 [T11](../mvp-plan.md#t11-实施契约与验证方案)，可执行入口见[开发规范](standards.md#t11-自动刷新与原操作联动入口)。

工作台按启动 / 卷 / 代次检查有界变更历史，真实影响固定 `/data` 的事件才触发重查；串口和图形写入使用同一来源。目标跨页时每轮最多查询一页，最多 128 页 / 4096 项，定位后选中并滚动到真实条目；命令与详情优先，输入草稿不被清空。事件缺口明确提示后重查第一页，连续变化最多重启四次后停止，服务换代重新订阅。文件区保留原修改操作来源，查询另有 ID；终端历史保持原始类型、字节与 ID，不能改写成新列表。

| 验证 | 本批事实与范围 |
| --- | --- |
| 静态 / 链接 | fmt / check / 严格 clippy、105 项宿主测试（28 xtask、77 kernel）、dev / release ELF 链接通过；最终修复后重跑宿主测试、kernel 全特性与 xtask 严格 clippy、fmt 及双配置链接 |
| 宿主状态 / FAT | 新增七项 T11 测试覆盖 201 个既有条目后的跨页新文件、草稿与历史快照、原 ID 详情、无关目录 / 纯拒绝、事件缺口与已消费事件淘汰、部分失败 / 离线、连续变更停止与手动恢复、服务换代及原始 List I/O 原因保留；使用真实 FAT fixture，错误注入边界单独标记 |
| T11 图形创建 | 图形 `write linked.txt payload` 后自动显示并选中真实文件；文件区打开原 CreateText 操作详情，列表查询 ID 与写入 ID 不同；旧 ls 结果仍为原快照，同名拒绝不触发重查，冲突详情仍指向原失败操作 |
| T11 分页 | seed + 200 个既有条目，图形创建 `later.txt` 后自动逐页查询，跨七页找到目标并选中；原 ls 保持第一页的 32 项快照；没有发送手工 Refresh |
| T11 失败 | FileSync 单次写失败注入保留真实失败阶段、部分修改及未确认持久化；自动列表明确 Offline / failed，文件区详情仍为原 Failed 写入，help 可执行且不盲目重试。独立读盘观察到失败文件零长，不据此宣称持久化成功 |
| 外部命令 | 通过真实 UART 逐字发送并确认 `write external.txt payload`，图形列表自动出现文件，详情关联原串口操作；未把串口写入伪装成图形历史。输送复用 T09 有界实现，原 T09 七例及坏日志负对照回归通过 |
| QEMU / 回归 | 共 19 次无窗口 VM：T11 初轮四例与最终候选四例，T10 三例、T09 七例及默认只读启动一次；全部通过。最后四例覆盖最终生产逻辑；其余回归来自此前候选，不宣称最终候选完整 69 次套件通过 |
| 独立磁盘 / 帧 | guest 退出后用既有 mtools / dosfstools 核对精确路径、`payload` 七字节、seed 与分页材料，DATA 外不变；只读盘摘要不变。真实 QMP 帧另做字体 / 背景 / 指针检查及损坏像素负对照；只读默认 / T10 分页继续按实际步骤回放逐像素比较，可写 T11 不宣称宿主像素回放 |

**最终复核修正：**发现自动 List 本身发生 I/O 失败并使服务离线时，状态订阅会额外查询一次 Offline，覆盖先前的原始 List 原因。已改为保留现有错误，离线状态仍立即绘制；补 `failed_list_keeps_original_io_cause_instead_of_replacing_it_with_offline` 回归，使用只在第二次 List 返回 Io / List 的测试适配器，其余请求委托真实 FAT。该项是宿主明确注入，不冒充真实设备故障；真实 QEMU 最终四例重新验证自动联动和 FileSync / Offline 路径。没有因这一修正放宽任何已有断言。

**候选与运行定位：**忽略目录 `evidence/t11-link-20261103-ad150b1/` 保存初轮和 `io-error-preservation` 源码快照 / 摘要 / 差异、最终验证索引、真实帧预览及资源审计。初轮 T11 为 `target/xtask-63939-1793709402070056000-0/`，最终四例为 `target/xtask-11136-1793711022142011000-0/`；T10 / T09 / 默认分别为 `target/xtask-69166-1793709574509421000-0/`、`target/xtask-86353-1793709711781202000-0/`、`target/xtask-97681-1793709931326407000-0/`。最终 105 项宿主测试在 `target/xtask-3268-1793710666036118000-0/`；dev / release 链接为 `target/xtask-8164-1793710752171523000-0/`、`target/xtask-10564-1793710908674812000-0/`。静态检查及复用缓存为 `target/xtask-61299-1793709082118281000-0/`。后续仅文档收口，不改写初轮证据为最终全套。

**资源与清理：**最初批准 18 次无窗口 VM，随后为最终四例复验追加至总计 19 次；单次 60 秒，40 张任务专用 1 GiB 稀疏 raw，盘及 FAT 最多 1.5 GiB、其他验收产物最多 2 GiB、自动执行累计最多 30 分钟，不开窗口。实际 19 次、40 张 raw、63 份 FAT 材料，盘分配 372113408 字节（约 355 MiB），其他材料保守约 1.59 GiB，记录子进程累计约 413 秒，最长 VM 约 5.4 秒。清理本批准备目录 `target/xtask-55799-1793708663548918000-0/checks` 的可重建缓存 273678336 字节，精确归属核验后操作，日志和最终产物均保留。口径含准备与验收子进程、任务输出和触及共享缓存的保守分配，精确最终值见 resource-audit.json。所有启动子进程均有对应退出记录，容器 / QMP / console socket 已关闭，无待手动关闭的后台资源；盘、VARS、候选和帧保留。

**交付边界：**T11 实现与文档本地提交为 `66ee826`，不含 push、PR、发布、部署或远端 CI。完整 AT05 / AT06 / AT07 / M1、完整 69 次 VM、正常电源、同盘正常重启、安装、真机和长文件响应未验收；Cocoa 物理修饰键补验沿用 T10 未完成状态。本批无 GUI 尝试，不继承旧窗口额度；当时未验的正常电源随后见第 2.24 节，当前接续由 current 维护。

### 2.24 T12 正常同步与电源验收

2026-11-03，基于 dev / `66ee826`，按所有者要求先补 [T12 实施契约](../mvp-plan.md#t12-实施契约与验证方案)，再实现和验证；运行时为未提交候选，后按日终授权提交为 `9bd922d`。入口见[开发规范](standards.md#t12-正常同步与电源入口)。复用唯一服务、FAT、Shell、Workbench、VirtIO 与 ACPI 只读表映射，无新增依赖、下载、lockfile、工具链、CPU 特性或磁盘格式变化。QEMU 协议来源与许可区分见[许可与来源](../governance/licensing-and-sources.md#本机-qemu-与随包固件)。

`sync` / `reboot` / `shutdown` 由同一九命令表解析并调用类型化服务；单 BSP 独占服务先停写 / Drain，再经真实 FAT 卷同步、unmount 和设备 flush。先前修改请求已完成文件 flush，无跨请求文件句柄或异步写缓存，不虚构再次刷新文件。纯 sync 不产生文件变更事件，成功后恢复写入；电源准备保持门禁，之后必须确认 reset=0、bus master 关闭及 DMA 安全，再调用固定 FADT / ICH9 电源寄存器。准备输出明确为 Prepared / power_completed=false；后续平台阶段和错误更新原操作记录，工作台显示 live power 状态，终端历史保留原快照。诊断洪流不能挤掉该电源记录，其他记录仍按原容量淘汰。

| 验证 | 本批事实与边界 |
| --- | --- |
| 静态 / 链接 | 最终 fmt / check / 严格 clippy、111 项宿主测试（29 xtask、82 kernel）、dev / release ELF 链接通过。准备阶段的 clone 切片、可合并条件及多余借用警告已修正，未放宽检查；首次 xtask 失败日志保留 |
| 宿主契约 | FADT 校验和 / 长度 / GAS / 固定端口拒绝；真实 FAT sync、无虚构 ChangeEvent、同步后继续写、只读真实设备 flush、Prepared / Stopped / Requested 状态、同 ID 后续错误、停写、40 次诊断查询后的记录保留及设备 stop 超时阻断通过。QMP 缺失 / 重复 / host 请求 / 错误原因 / 混合回复的负对照通过 |
| 正常 sync / shutdown | 图形命令创建 power.txt 的七字节 payload，sync 成功后仍能创建 after.txt；shutdown 前同步、设备停止和寄存器请求顺序及原操作 ID 一致。QMP guest-shutdown 事件与 code=0 自然退出共同确认，不能仅凭串口请求行判成功 |
| 受控 reboot | 图形 reboot 产生 guest-reset 事件并自然退出；随后第二个 QEMU 进程使用同一 DATA 路径，cat 返回原七字节，再正常 shutdown。两个进程各有新 OS 随机 boot_id；独立脚本比较 guest 身份、操作 ID 与 boot-id.bin，且确认 DATA 路径一致。保留 -no-reboot；这是两进程受控链，不宣称同一 QEMU 进程内连续重启 |
| 失败与界面 | VolumeSync / DeviceFlush 明确单次适配器失败、平台能力拒绝均保持原阶段与原 ID，无 STOP / REQUEST；后续写入 ShuttingDown，help 与 explain 仍工作。首轮视觉复核发现标题按设备能力仍显示 WRITABLE，已改为当前门禁 WRITES BLOCKED，并对正常准备 / flush 失败各补一次真实 VM 复验 |
| 本批 QEMU 范围 | 共 22 次无窗口：T12 首轮七类 / 八进程，最终画面两例；T11 四例、T09 七例及最终默认只读启动一次。六个电源进程自然退出，其余按各自终态由宿主停止。T11 / T09 来自文案修正前候选；最终仅改电源状态下的卷标题及白名单选择入口，不把上述结果改写成最终完整 77 次套件通过 |
| 独立磁盘 / 帧 | 45 张任务 raw、71 份 FAT 材料；guest 退出后 mtools / dosfstools 核对精确文件清单、长度、字节与结构，DATA 外不变；只读盘摘要不变。真实 QMP 帧、字体 / 背景 / 指针与损坏像素负对照通过；最终默认只读路径保留同视图输入回放和逐像素比较，可写电源案例不宣称宿主像素回放 |

**候选与运行定位：**忽略目录 `evidence/t12-power-20261103-66ee826/` 保存首轮 / 最终源码清单、差异和新增源副本、独立身份报告、ELF / 运行索引、实际帧的无损 PNG 预览及资源审计。首轮 T12 为 `target/xtask-66926-1793713164383551000-0/`；最终两例为 `target/xtask-86471-1793713578250174000-0/`；T11 / T09 为 `target/xtask-74910-1793713349226506000-0/`、`target/xtask-79984-1793713428812160000-0/`；最终默认为 `target/xtask-89344-1793713675707642000-0/`。最终宿主测试 / 静态检查为 `target/xtask-87676-1793713628365912000-0/`、`target/xtask-88527-1793713662198239000-0/`；最终 dev / release 链接为 `target/xtask-89725-1793713676998553000-0/`、`target/xtask-89724-1793713676995561000-0/`。

**资源与留存：**所有者单独批准 24 次无窗口进程（单次 60 秒）、48 张 1 GiB 稀疏 raw，盘 / FAT 新增分配 1.5 GiB、其他构建 / 证据 2.5 GiB、自动执行 40 分钟，不开窗口；两个 reboot 进程分别计数，失败计入，不含提交或远端动作。实际 22 次、45 张 raw、71 份 FAT，盘材料 417595392 字节（约 398.3 MiB），其他材料保守约 1.94 GiB，记录子进程累计约 416 秒，最长 VM 约 7.7 秒。口径含准备失败、验收、最终构建和触及共享缓存的保守分配，未清理任何任务缓存；精确值与生成入口见 resource-audit.json / audit.py。启动子进程均有退出记录，容器与 QMP / console socket 均关闭；专用盘、VARS、缓存、源码候选、帧和日志保留，无待手动关闭的资源。

**未验证面：**设备停止超时、平台请求后未被执行的恢复路径由宿主状态测试验证，未制造真实 DMA 复位失败或不响应的硬件电源端口；真实故障案例为明确适配器注入。完整 77 次套件、完整 AT14（含安装后循环）、M1 Golden Path、同进程连续重启、安装、真机、远端 CI 及新原生窗口未验收；Cocoa 物理修饰键补验沿用此前未完成状态。以上验收阶段未暂存或提交；随后按日终授权本地提交为 9bd922d，无 push、PR、发布或部署。常规 run --gui 仍用原交互监视器，专用电源退出 / 重开流程未接入该入口；这是日终静态核对发现的入口限制，未新增原生窗口运行结论，详见开发规范。下一项由 current 维护。

### 2.25 T13 M1 自动演示首轮验收

2026-11-09，从 `dev` / `c55ff01` 的工作区候选运行 [T13 自动演示](standards.md#t13-m1-自动演示入口)及 `t12-volume-fail` 对照。固定 QEMU 11.1.2、pc-q35-11.1、TCG、OVMF、现有 Debian FAT 工具和项目 nightly。正常演示使用普通 release 内核，失败对照使用单独 boot-test 内核和专用 DATA。`evidence/t13-demo-20261109-c55ff01/initial/` 保存候选基线、变更补丁、新文件与 SHA-256 清单，运行前后内容核对一致。清单 SHA-256 为 `ee7c193a67d499c8b9d0b4845340a43149ecdf9774669770014d34c9b0da8c4d`，报告文档在运行后更新。

| 用例 | 实际结果 |
| --- | --- |
| 宿主与链接 | fmt、check、严格 Clippy、112 项宿主测试（30 xtask、82 kernel）、dev / release ELF 链接通过。次启校验的宿主对照拒绝改动字节、错误的拒绝类型和复用启动身份。 |
| 首启 | QMP 键鼠输入 `write /data/hello.txt "hello RadishRoot"`，文件区自动出现并选中，详情保留原创建 ID 及 Validate、Write、FileSync、DeviceFlush 等事件。同名写入返回 `AlreadyExists`，错误详情关联该次拒绝 ID，副作用为零。 |
| 正常关机与独立读盘 | 两次 `shutdown` 均先同步再停止设备及请求电源，QMP 记录 `guest-shutdown`，进程自然退出码 0。首启退出后 mtools / dosfstools 核对路径、原始 16 字节、FAT 结构与 DATA 外区域，校验通过后才再启动。 |
| 同盘再启动 | 新进程只读打开同一 DATA，列表和 `cat` 读回原内容，新 `boot_id` 与首启不同，`explain` 原操作返回 `ForeignBoot`。独立脚本确认整盘 SHA-256 与次启前一致。 |
| 卷同步失败 | 独立盘的单次 VolumeSync 适配器注入保留原阶段和 ID，未出现设备停止及平台电源请求。后续写入返回 `ShuttingDown`，help 可执行。宿主按失败终态回收该进程，独立校验盘字节和 DATA 外区域。 |
| 帧与证据边界 | 三个进程共 15 张真实 QMP 帧，通过独立像素断言与损坏像素对照。AT05 记录自动部分覆盖。人工 GUI、Cocoa 实体修饰键、AT06 宿主与 guest 等价复验、AT07 及 M1 输入延迟和内存测量待补。 |

正常演示在 `target/xtask-90839-1794222873648763000-0/`，失败对照在 `target/xtask-92263-1794222922029138000-0/`。每个目录有 `steps.txt`、串口、QMP、帧报告、盘与 FAT 工具输出。忽略证据目录的 `audit.py` 独立复核实际退出、操作 ID、两次启动身份、字节、磁盘摘要及失败隔离，生成 `resource-audit.json`。

批准上限为 6 次无窗口进程，每次最多 60 秒，10 张专用 1 GiB 稀疏 raw，盘及 FAT 分配 512 MiB、其他 2 GiB、总执行 15 分钟。实际 3 次启动、5 张 raw、9 份 FAT，盘及 FAT 分配 49,840,128 字节，其他含缓存增量约 198.6 MiB，运行窗口 74 秒，最长 VM 6.341 秒。78 个记录子进程、8 个任务容器名和 6 个私有 socket 路径均复核无残留。保留盘、VARS、日志、帧和候选。

### 2.26 T13 Cocoa 人工演示首窗部分证据

2026-11-09，从 `dev` / `408bac8` 的工作区候选运行 [`xtask demo --gui --timeout-secs 300`](standards.md#t13-cocoa-人工演示入口与清单)。沿用 QEMU 11.1.2、pc-q35-11.1、TCG 和固定固件。运行前的 fmt、check、严格 Clippy、114 项宿主测试（32 xtask、82 kernel）与 dev / release ELF 链接通过。候选变更清单 SHA-256 为 `07243c09ce0537026b433bf9dd573098df0c63d19af6517d39e585dfb63b31cd`，运行前后内容核对一致，报告文档在运行后更新。

首窗已注册到宿主窗口会话，初始处于后台。将 Cocoa 窗口置前后，guest 收到两个带 Shift 的双引号字符，创建 `/data/hello.txt` 成功并自动刷新。点击文件区后原写入详情显示同一 ID。保存初始、自动列表和原写入详情三张实际 QMP 帧及相应输入记录，QMP 记录只有取证调用。独立脚本核对了两个 Shift 组合、鼠标释放、自动列表来源、同 ID 详情、帧几何及摘要。

首窗达到 300 秒时限，返回 124，宿主回收进程。最后完成的检查点为原写入详情。Tab / Enter、冲突、正常关机、写入后的独立读盘和同盘次启未取得证据。正常退出后生成的像素验收报告本轮未生成。第二个窗口未启动，本次窗口验收为部分覆盖。

运行目录为 `target/xtask-13855-1794223822292707000-0/`，候选、命令日志和独立复核入口见 `evidence/t13-cocoa-20261109-408bac8/`。批准额度为一次同盘演示、两次顺序启动，每窗最多 300 秒，2 张专用 1 GiB 稀疏 raw，盘及 FAT 分配 256 MiB，其他产物 1 GiB，整轮 15 分钟。实际 1 次启动、2 张 raw、3 份 FAT，运行窗口 314 秒，盘及 FAT 19,365,888 字节，其他约 112.5 MiB。已核对 27 个进程、3 个任务容器名和 2 个私有 socket 路径无残留，保留盘、VARS、候选、日志和帧。

### 2.27 T13 Cocoa 两窗复验与鼠标证据缺口

2026-11-09，以干净的本地 `dev` / `5cf738e` 运行一次 `xtask demo --gui --timeout-secs 300`。两窗置前后由所有者按一次性交接的清单操作，QMP 只做握手和取证。首窗通过全部检查点和六帧像素断言，涵盖实体 Shift 引号、自动列表、鼠标打开同 ID 详情、Tab 焦点、Shift+Tab 与 Enter 关闭详情、同名冲突。所有者提供的两张首窗截图显示创建成功与 `AlreadyExists`，拒绝的写入字节数为 0。

两次关机均有 guest `SHUTDOWN` 事件和自然退出码 0。中间独立 mtools / dosfstools 核对 16 字节 `hello RadishRoot`、FAT 结构与 DATA 外区域。次窗只读打开同一 DATA，`cat` 读回原字节。独立脚本从 guest 键盘记录重建 `explain ede34b4b6fdcbf45bd726ad0d2c844d8:3`，确认 ID 与首窗创建一致，冒号有 Shift 记录，返回 `ForeignBoot` 符合预期。结束后独立计算整盘摘要，与次启前一致。

次窗四张 QMP 帧已保存，guest 日志记录键盘释放 84 次、鼠标释放 0 次。入口在验证鼠标释放时返回 1，次窗像素验收报告未生成。现有证据无法确定鼠标释放未记录的原因。Cocoa 整体验收维持部分覆盖。

运行目录为 `target/xtask-23143-1794225345300438000-0/`，运行日志和复核脚本见 `evidence/t13-cocoa-retry-20261109-5cf738e/`。本轮批准两次顺序启动、每窗最多 300 秒、2 张专用稀疏 raw、盘及 FAT 分配 256 MiB、其他产物 1 GiB、整轮 15 分钟。实际两次启动分别为 224.625 和 126.035 秒，整轮 368 秒。2 张 raw、4 份 FAT 实际分配 23,560,192 字节，其他约 153.8 MiB。40 个记录进程、4 个任务容器和 4 个私有 socket 路径均复核无残留，盘、帧和日志保留。

### 2.28 T13 Cocoa 按窗口职责验收

2026-11-09，基于本地 `dev` / `45a8903` 划分 Cocoa 的输入验收。首窗保留鼠标释放及打开原写入详情的实体点击断言，次窗校验键盘释放及 Shift 冒号。普通 `run --gui` 与完整交互用例仍校验键盘和鼠标。候选工作区补丁及 SHA-256 清单保存在 `evidence/t13-cocoa-scoped-20261109-45a8903/`，运行前后源码一致。115 项宿主测试（33 xtask、82 kernel）、fmt、check、严格 Clippy 及 dev / release 静态 ELF 链接通过。回归覆盖次窗仅有键盘记录可进入验证、缺键盘仍失败及首窗缺鼠标仍失败。

两窗均由操作者实体输入。首窗通过自动刷新、鼠标打开同 ID 详情、Tab 焦点与键盘关闭详情、同名拒绝和正常关机。次窗以键盘执行 `ls`、`cat`、`explain` 和 `shutdown`。原操作 ID `50a58bbf69813c0b1251239c9dcd88dc:3` 从输入轨迹重建后与首窗一致，Shift 冒号与 `ForeignBoot` 均有记录。操作者三张截图分别确认首窗创建、同名冲突及次窗只读和旧引用拒绝。

两次 QMP 均记录 `guest-shutdown`，进程自然退出码为 0。首窗退出后独立 mtools / dosfstools 校验 16 字节 `hello RadishRoot`、FAT 结构与 DATA 外区域。次窗打开同一 DATA 只读复核，结束后整盘 SHA-256 与次启前一致。两窗分别通过 6 帧和 4 帧像素断言，入口返回 0，AT05 在该固定候选通过。AT06、完整 AT07 与 M1 资源测量仍待验。

运行目录为 `target/xtask-39690-1794226490269274000-0/`。批准上限为两窗各 300 秒、2 张专用 1 GiB 稀疏 raw，盘及 FAT 分配 256 MiB、其他产物 1 GiB、总执行 15 分钟。实际两窗分别为 274.926 秒和 137.872 秒，整轮 433 秒。2 张 raw、4 份 FAT 实际分配 23,560,192 字节，其他约 154 MiB。45 个记录进程、4 个任务容器及 4 个私有 socket 路径均核对无残留。盘、帧、候选和日志保留，复核脚本生成 `resource-audit.json`。

### 2.29 T13 AT06 宿主与串口 guest 等价

2026-11-09，在本地 `dev` 的 `b8974ff` 基线上冻结候选，运行 `xtask test --vm --shell-equivalence --timeout-secs 60`，返回 0。两侧输入文件的 2151 字节完全一致，QEMU 11.1.2 的 guest 逐字节确认接收。8 条结构化回复和 2 条超限通知顺序一致，只归一化已核验的启动身份与卷身份，保留操作序号。缺参数及未知命令均无操作 ID。1024 字节命令写入成功，同名请求在 Create 阶段被拒且无写入，1025 字节命令被整行丢弃，随后仍可读回原内容。缺回复、错误伪装成功及缺少设备停止的三个负对照均被拒。

guest 确认设备停止后由宿主结束 QEMU。随后 mtools / dosfstools 独立确认卷内只有 `at06 note.txt`、精确 1002 字节及 FAT 结构通过，DATA 外字节比较通过。图形终端补验单列。

批准额度为 1 次无窗口启动、每次 60 秒、2 张专用 1 GiB 稀疏 raw、盘及 FAT 实占 128 MiB、其他产物 1 GiB、整轮 5 分钟。实际启动 1 次，含回收耗时 29.718 秒，整轮 46.12 秒。2 张 raw 和 3 份 FAT 实占 19,431,424 字节，其他产物按保守口径为 197,529,600 字节。24 个子进程、2 个任务容器和 1 个私有串口目录均核对已退出或移除。

运行材料保存在 `target/xtask-76006-1794227775477840000-0/`。候选补丁、运行前后核对的源码 SHA-256、独立复核脚本与 `resource-audit.json` 保存在 `evidence/t13-at06-20261109-b8974ff.khTffT/`。

### 2.30 T13 AT06 图形终端补验

2026-11-09，在本地 `dev` 的 `11e91f9` 基线上冻结候选，使用 QEMU 11.1.2 运行 `xtask test --vm --workbench-equivalence --timeout-secs 60`，返回 0。QMP 驱动实际 PS/2 键盘，从 guest 解码事件重建的 2151 字节与宿主夹具、已验串口夹具一致。缺参数、未知命令及同名拒绝的类型和副作用与宿主相同。8 条结构化回复逐项匹配，比较前校验启动及卷身份，并独立核对启动读取、文件区初始列表及写入后自动刷新三条图形入口额外记录，再按用户命令的顺序对照操作编号。

1024 字节输入创建文件，1025 字节输入显示行长限制提示。Enter 清空草稿，终端仍只有 5 条结果，下一条 `cat` 正常返回原始 1002 字节。4 帧像素检查通过，保留初始、超限、清空和恢复帧及实际键盘轨迹。guest 退出后，独立 mtools / dosfstools 确认唯一文件 `at06 note.txt`、精确字节、FAT 结构与 DATA 外字节。结合第 2.29 节，AT06 在 M1 范围通过。

批准额度为 1 次无窗口启动、每次 60 秒、2 张专用 1 GiB 稀疏 raw、盘及 FAT 实占 128 MiB、其他产物 1 GiB、整轮 5 分钟。实际启动 1 次，含回收耗时 19.291 秒，整轮 40.238 秒。2 张 raw 和 3 份 FAT 实占 19,431,424 字节，其他产物按保守口径为 200,986,624 字节。29 个子进程、2 个任务容器和 2 个私有 socket 目录均核对已退出或移除。

运行材料保存在 `target/xtask-90668-1794228536178539000-0/`。候选补丁、源码 SHA-256、截图预览、独立复核脚本与资源报告保存在 `evidence/t13-at06-workbench-20261109-11e91f9.wWBHmL/`。

### 2.31 T13 AT07 工作台交互验收

2026-11-09，在本地 `dev` 的 `1c4c795` 基线上冻结候选。QEMU 11.1.2 离线运行 `xtask test --vm --workbench-layout --timeout-secs 60`，返回 0。guest 实际记录两次鼠标释放、十次 Tab 和五次 Enter，核对 1024 × 768 下的单双面板切换、焦点顺序、详情开关和文件区刷新。图形终端以文字显示 `ReadOnly` 及原失败阶段，详情保留同一操作 ID。只读写入拒绝的副作用为零，整盘 SHA-256 启动前后相同。

双面板初始、终端铺满、操作详情、文件区铺满、键盘刷新和双面板恢复共六帧。每帧以 guest 输入轨迹在宿主只读重放，逐像素一致，并通过独立的字形、焦点边框、留白和损坏像素对照。实际 framebuffer stride 为 4096 字节，RGB 位移为 16 / 8 / 0。结合第 2.18 节的裁剪、非紧密 stride 和实际图形输入证据，AT07 的 M1 范围通过。

批准额度为 1 次无窗口启动、每次 60 秒、1 张专用 1 GiB 只读稀疏 raw、盘及 FAT 实占 64 MiB、其他产物 1 GiB、整轮 5 分钟。实际启动 1 次，含回收耗时 4.740 秒，整轮 21.510 秒。1 张 raw 和 2 份 FAT 实占 6,848,512 字节，其他产物按保守口径为 113,188,864 字节。36 个子进程、1 个任务容器和 2 个私有 socket 目录均核对已退出或移除。

帧、重放结果、输入轨迹和只读盘保存在 `target/xtask-96024-1794229063397513000-0/`。候选补丁、源码 SHA-256、截图预览、独立复核脚本和资源报告保存在 `evidence/t13-at07-workbench-20261109-1c4c795.Ia4NKj/`。

### 2.32 T13 M1 空闲输入与内存测量

2026-11-09，以本地 `dev` 的 `bcab8dd` 为基线，使用 QEMU 11.1.2 / TCG、pc-q35-11.1、1 个 vCPU、512 MiB guest RAM，在 Darwin 27.0.0 arm64 宿主运行空闲测量。宿主 1 分钟负载在运行前后分别为 5.48 和 5.06。100 个 A / B 按下样本从 guest i8042 接收 make 字节到 framebuffer 写入完成，分别用同一 HPET 时钟记录。独立复算的最近秩 P95 为 **18.500 ms**，低于 150 ms 目标，最短 15.353 ms，最长 19.830 ms。第 99 和 100 次输入的画面在输入行可区分，并与宿主重放逐像素一致。

| 内存口径 | 实测 |
| --- | --- |
| 内核镜像保留范围 | 671,904 字节 |
| 堆 | 容量 1 MiB，帧边界采样最大 1,472 字节 |
| Framebuffer 与后台页 | framebuffer 跨度 3,145,728 字节，带哨兵后台页分配 3,153,920 字节 |
| DMA | 空闲时队列占 2 页，共享页为 0 |
| UI | View 内联 1,224 字节，结果历史限 16 条和 256 KiB，行输入上限 1024 字节 |

堆用量为帧边界采样。UI 动态分配及 FAT 临时量包含在堆或栈的对应口径内，未单列。复制负载测量按 T25 / AT18 留待真实复制流程。

制盘后，沙盒拒绝了宿主型号的 `sysctl` 查询，当时 QEMU 尚未启动。去掉该查询的硬依赖，保留宿主系统、架构和负载记录。随后用一次性适配复用原只读镜像，核对整盘 SHA-256、启动模式及内核读回字节后启动。适配已撤除，补丁与日志保留。启动前后整盘 SHA-256 相同。

实际无窗口启动 1 次，含回收 8.381 秒。从首次执行到测量返回共 129.488 秒。1 张专用 1 GiB 只读稀疏 raw 和 2 份 FAT 实占 6,881,280 字节，其他产物按保守口径为 215,621,632 字节，均在批准额度内。51 个子进程、1 个任务容器和 2 个私有 socket 目录均核对已退出或移除。

原盘保存在 `target/xtask-28006-1794229860803714000-0/`，原始样本、帧和 `m1-measurement.json` 保存在 `target/xtask-35608-1794229963782384000-0/`。候选补丁、复用适配、校验清单、截图预览与独立复核脚本保存在 `evidence/t13-m1-measure-20261109-bcab8dd.lP6dJ5/`。

### 2.33 M1 内部预览候选核对

2026-11-09，在干净工作区冻结本地 `dev` 候选 `bc27a119f7ded49156a212ae632f56bf5ed1bb4e`。与已回流的 `c55ff01` 比较，工具链、锁文件、固件清单、文件服务、FAT 与正常电源实现均相同。相关运行变化集中在 T13 的演示编排、boot-test 模式与输入采样。静态核对未发现新的 P0 / P1，运行门槛仍由下列复验决定。候选用途为 M1 内部预览。

候选通过仓库治理、fmt、宿主与裸机 check / 严格 Clippy、116 项常规宿主测试、AT06 定向宿主测试及 dev / release 静态链接。普通 release 的 SHA-256 为 `106a7b52388c436943b8c801be0c3ead633b4e8d5be99058af1d6c09d1174fb2`，与第 2.25 和 2.28 节的 release 不同。boot-test 的 SHA-256 为 `0ece91cd66d93886b4aae1342e6becbdf86692682c709d2b91096cfc10766e87`，与第 2.32 节测量用盘内核逐字节一致。Git 树清单、变动路径及 ELF 摘要保存在 `evidence/m1-preview-20261109-bc27a11.n1Jd7L/`。

| 待复验证据 | 现有入口 | 无窗口启动 / 新建 raw | 核对目标 |
| --- | --- | ---: | --- |
| AT05 自动主路径 | `xtask demo` | 2 / 2 | 以候选 release 写入、自动列表、同 ID 详情、冲突、两次正常关机、独立读盘和同盘重开 |
| AT14 的 M1 写回失败对照 | `xtask test --vm --power-cases t12-volume-fail,t12-flush-fail` | 2 / 5 | 各自独立盘上的卷同步与最终 flush 注入，均保留原因和停写状态并阻断平台请求 |
| AT06 串口与图形终端 | `xtask test --vm --shell-equivalence`、`xtask test --vm --workbench-equivalence` | 2 / 4 | 同一夹具对照两种入口，核对错误、整行丢弃、恢复和独立读盘 |
| AT07 工作台与受影响的 T07 输入 / 绘制 | `xtask test --vm --workbench-layout`、`xtask test --vm --graphics-cases t07-input-overflow,t07-clipping` | 3 / 3 | 工作台布局和焦点、PS/2 队列丢失恢复及真实 framebuffer 裁剪 |
| 空闲输入与内存 | `xtask test --vm --m1-measure` | 1 / 1 | 在同一候选上贯通正式入口的制盘、100 次输入采样和报告 |
| 无窗口合计 | 每条命令统一加 `--timeout-secs 60` | 10 / 15 | 先执行自动主路径，任一项失败即保留现场并停止本轮 |

第 2.28 节的实体键鼠证据继续保留为历史结果。候选 release 摘要已变化，自动批通过后需再按窗完成一次 Cocoa 实体键鼠演示，窗口额度另计。M0 存储边界、T06 异常和 T12 已验证的独立受控 reboot 保留各自候选记录。上述定向范围补验本批变化所触及的路径，完整 77 次套件、安装及复制负载分别按其阶段契约处理。

### 2.34 M1 候选无窗口复验与空间盘点

2026-11-09，按第 2.33 节在 `bc27a119f7ded49156a212ae632f56bf5ed1bb4e` 的代码与配置上执行七组无窗口复验，全部返回 0。自动主路径两次自然关机并独立读盘，第二次只读重开同一 DATA。卷同步与设备 flush 失败均阻断电源请求。AT06 串口和图形等价、AT07 工作台、PS/2 溢出恢复及 framebuffer 裁剪均通过。正式空闲测量入口采集 100 个有效样本，独立复算 P95 为 16.302 ms。独立核对各盘读回的 ELF 摘要，自动演示使用候选 release，其余用例使用候选 boot-test。

批准额度内共运行 10 次 QEMU，最长 30.119 秒，整批 258.936 秒。15 张专用 1 GiB 稀疏 raw 和 26 份 FAT 材料实占 135,823,360 字节，其余新增产物按保守口径约 894 MiB。251 个子进程、19 个任务容器和 19 个私有 socket 均核对已回收。保留候选、盘、帧和日志。七组运行目录、子进程状态与独立审计见 `evidence/m1-preview-20261109-bc27a11.n1Jd7L/headless-audit.json`。

本批完成后按文件系统分配块盘点。仓库实际占用约 32.01 GiB，其中 `target/` 为 31.50 GiB，`work/` 为 0.20 GiB，`evidence/` 为 0.31 GiB。303 张 raw 和 500 份 FAT 的逻辑容量合计约 588.70 GiB，实占约 2.39 GiB。截图约 896 MiB，日志和输入轨迹约 94 MiB，固件变量约 168 MiB，均已计入仓库总量。

| 清理候选 | 按已分配块估算 | 条件 |
| --- | ---: | --- |
| 历史 Rust 编译中间产物 | 25.69 GiB | 删除缓存目录，保留独立 ELF、盘、帧和日志 |
| 活跃 Rust 编译中间产物 | 1.31 GiB | 等当前候选完成后再清，下一次构建会重编 |
| 早期成功用例的 FAT 材料 | 1.01 GiB | 核对归档后按文件处理 |
| 早期成功用例的 227 张测试盘 | 0.83 GiB | 核对归档后按文件处理，原盘状态随删除消失 |
| 以上合计 | 28.84 GiB | APFS 共享区块和快照可能使实际增加的可用空间更少 |

盘点去重硬链接，排除 T13 与本轮候选盘、失败或未知结果的盘、离线依赖和共享 Docker 工具镜像。逐路径数据见同目录 `disk-inventory.json`、`test-images.tsv` 和 `disk-cleanup-candidates.tsv`。

按所有者批准的范围，随后仅删除历史 Rust 编译中间产物，共 784 个缓存目录。删除前复核了路径、文件数、逻辑大小及硬链接归属，两个增量缓存的已分配块合计比盘点少 1,204,224 字节。删除后 `target/` 实占由 31.50 GiB 降至 5.81 GiB，减少 27,580,612,608 字节（25.69 GiB）。宿主数据卷清理前后可用空间由 337.98 GiB 增至 363.54 GiB，实测增加 27,443,200,000 字节（25.56 GiB）。保留路径的文件元数据摘要一致，803 项盘与 FAT 材料的逻辑大小及分配块逐项复核通过，候选 ELF 摘要通过。活跃缓存、内核成品、测试盘与验收证据均保留。精确删除清单及测量值见同目录 `historical-rust-cleanup-result.json`。

### 2.35 M1 候选 Cocoa 预填复验

2026-11-09，按第 2.33 节在 `bc27a11` 普通 release 内核上完成两窗 Cocoa 复验。上一次同内核复验的次窗查询了本次启动的读取 ID，返回读取详情，入口因缺旧 ID 拒绝证据返回 1。该次盘、三张操作者截图与复核报告保存在 `evidence/m1-preview-20261109-bc27a11.n1Jd7L/` 及报告指向的运行目录。本次仅在宿主验收工具加入前缀预填，35 项 xtask 宿主测试、严格 Clippy 与仓库检查通过。运行中独立读回的 release ELF SHA-256 与第 2.33 节候选一致。

首窗由操作者完成创建、自动列表、鼠标打开原写入详情、Tab 焦点、键盘关闭详情及同名拒绝。首窗正常关机后，独立 mtools / dosfstools 核对 `hello.txt` 的 16 字节与 FAT 结构，DATA 外字节一致。次窗只读打开同一 DATA，实体键盘读回列表和原内容。QMP 日志中的 80 个按键事件仅组成 `explain` 和首窗启动 ID，预填文本留在输入栏。guest 记录预填后实体 Shift 冒号、数字 `3` 和 Enter，重建的完整操作 ID 与首窗成功写入一致，返回 `ForeignBoot`。两窗均以 `guest-shutdown` 自然退出为 0，次启前后整盘 SHA-256 相同。

两窗分别通过 6 帧和 5 帧像素检查，另核对了自动保存的预填与拒绝画面。操作者反馈本轮操作及界面结果与预期一致，本轮采用工具自动取帧作为界面证据。候选补丁、运行日志、资源记录与独立审计见 `evidence/m1-cocoa-prefill-20261109-bc27a11.DtXZ8Z/cocoa-audit.json` 所在目录，原始帧、输入轨迹、盘与日志保存在 `target/xtask-76221-1794233032666388000-0/`。

两窗分别耗时 118.100 秒和 54.590 秒，整轮 194.374 秒。2 张专用 1 GiB 稀疏 raw 和 4 份 FAT 实占 23,560,192 字节，其他新增产物按保守口径为 205,393,920 字节，均在批准额度内。46 个记录进程、4 个任务容器和 4 个私有 socket 路径已核对回收。结合第 2.34 节的同候选无窗口证据，T13 和 M1 内部预览的本地门槛通过。复制负载按 T25 / AT18 验证，完整 MVP 及发行验收按后续阶段执行。

### 2.36 T14 目录工作流实际验收

2026-11-16，在 `dev` 的 `1f773d0` 加工作树按钮布局修正上验证。使用 `nightly-2026-10-13`、QEMU `11.1.2`、`pc-q35-11.1`、1 vCPU / 512 MiB、清单固件和本机锁定工具镜像。T14 用普通 release 内核，ELF SHA-256 为 `af915820f4e750655e136092b7255664857d806d121d9642e29435609d5d8297`。`xtask check` 的 fmt、宿主与裸机检查及严格 Clippy 通过，`xtask test --host` 通过 124 项，AT06 定向夹具仍按默认标记跳过。

`--workbench-directories` 的可写首启经 QMP 驱动 guest PS/2 鼠标与键盘。核对路径栏、上级导航、两侧独立目录与显式同步，验证文件区创建目录和删除文件的原操作 ID、服务写回成功、终端相对路径、删除空目录及根目录 / 非空 / 越卷拒绝。删除确认在取消和提交两种焦点下分别取帧，背景点击与按键后，取消保留了原草稿、目录代次和对象。次启只读打开同一 DATA，验证终端 `cd` 与普通文件拒绝、文件区 Enter 导航、原始字节及只读修改拒绝。

两次均出现 QMP `guest-shutdown`，进程自然退出为 0，VM 分别约 10.920 秒、7.100 秒。首启退出后用 mtools `4.0.48-1` 与 dosfstools `4.2-1.2` 独立核对 FAT。盘面只有夹具 `seed.txt`、目录 `work/` 和其中的 `keep.txt`，文件字节完全匹配，DATA 外字节一致。只读重开前后整盘 SHA-256 均为 `5df389c9bb81e9baa9ae336be06ed8002396d42516fcb5c41701c0084b3f700a`。9 帧通过像素检查，确认框额外核对焦点色块。盘、帧、输入轨迹、独立 FAT 输出和运行报告均在 `target/xtask-81538-1794833208502130000-0/`。

首次 T14 启动的验收脚本在固定代次断言处停止，记录留在 `target/xtask-70745-1794832909054950000-0/`。改用场景预期代次后，两次 T14 启动通过，记录留在 `target/xtask-73601-1794832995988343000-0/`。随后 AT07 在 `target/xtask-78710-1794833053965815000-0/` 捕捉到工具栏第二行与刷新按钮重叠 3 像素。修正布局后重新执行 T14 两次启动，AT07 另以同源码的 `boot-test` 内核复验，6 帧独立像素和宿主重放一致，只读盘摘要不变。AT07 用例由宿主回收，记录留在 `target/xtask-80667-1794833184191294000-0/`。

本批最终计 7 次无窗口启动，单次限时 60 秒，累计 VM 与回收耗时 50.730 秒，从首次编排到最终真实验收约 338 秒。8 张专用 1 GiB 稀疏 raw 和 15 份 FAT 实占 80,674,816 字节，其余运行目录文件约 527,654,912 字节。7 个 VM、13 个具名任务容器和 14 个私有套接字目录均已核对回收。T14 的 AT08 子项本地通过，复制、重命名与显式覆盖随 T15 取得证据。

### 2.37 T15 复制、重命名与覆盖实际验收

2026-11-16，在 `dev` 的 `91bb356` 加工作树验收入口与故障注入接线上验证。使用 `nightly-2026-10-13`、QEMU `11.1.2`、`pc-q35-11.1`、1 vCPU / 512 MiB、清单固件及本机锁定工具镜像。普通 release ELF 的 SHA-256 为 `535ebc89e34eba07f87cd15cd21474b5707d4bbe1fd3a8766d418065978f8eeb`，故障启动的 `boot-test` ELF 为 `4ab3ac2b48bde60f79e4a6f20b13e5a3a99d630c9a770a2d80ecae8418ef66e9`。入口为 [`xtask test --vm --workbench-transfers`](standards.md#t15-重命名复制与覆盖入口)。

可写首启由 QMP 驱动 guest PS/2 键鼠。终端覆盖 `cp`、跨目录 `mv`、`cp --overwrite`、`write --overwrite`，核对默认冲突、同文件别名、源不存在和越卷拒绝。文件区经复制与跨目录重命名核对原操作详情，覆盖确认显示两端路径，默认聚焦取消。取消前发出背景点击和按键，核对原草稿及文件保留。显式确认成功后，结果与写回详情使用同一操作 ID。9001 字节二进制夹具跨过两个 4 KiB 边界。次启以只读方式打开同一 DATA，读回新路径和原始字节，核对新建复制、覆盖复制及覆盖写入的只读拒绝。

两次均记录 QMP `guest-shutdown`，QEMU 自然退出为 0，分别用时 20.407 秒和 9.409 秒。首启退出后用 mtools `4.0.48-1`、dosfstools `4.2-1.2` 独立核对文件路径及字节。盘面仅有 `input.bin`、`keep.bin`、`replace.bin`、`terminal.bin`、`text.txt`、`out/`、`out/moved.bin` 和 `out/graphmoved.bin`。取消目标 `keep.bin` 保留原字节，两处二进制覆盖与两个移动目标均匹配完整夹具，`text.txt` 恰为 `short`。`fsck.fat -n` 返回 0，DATA 外字节一致。只读重开前后整盘 SHA-256 同为 `f2b73866fee227f5026685153f9e544e3bd2aef677a2951b93c26a6fcd628e7b`。

独立故障盘在首块写入后注入 `Copy` 错误。guest 原操作详情记录目标已截断、已写 4096 字节、可能修改、未确认持久化及 `InjectedWrite` 首错，后续关机请求返回 `Offline`。宿主在终态后回收进程，用时 5.266 秒。只读独立观察确认源和其余夹具字节、DATA 外区域均匹配。目标的 `mcopy` 和 `fsck.fat -n` 均返回 1，记录显示原目录项仍申报 20 字节、簇链指向空闲簇，卷保留脏标记。`fsck.fat -n` 留下诊断并保持盘面原样。

最终 T15 启动共 11 帧通过像素检查。证据位于 `target/xtask-42652-1794836717768379000-0/`，正常读盘及故障观察分别在其 `fat-tools-42652-1794836757138111000-9/output/` 和 `fat-tools-42652-1794836791415999000-21/output/`。首次运行在两次正常关机后误将文件服务故障标记归入引导层，校验在故障独立读盘前终止，日志在 `target/xtask-40551-1794836581972177000-0/`。修正标记归类后使用新盘完整复跑。AT07 另以同源码 `boot-test` 内核通过 6 帧独立像素和宿主重放核对，只读整盘摘要一致，由宿主回收，记录在 `target/xtask-45302-1794836791971272000-0/`。132 项宿主测试及 `xtask check` 的格式、宿主与裸机检查和严格 Clippy 均通过，运行记录分别在 `target/xtask-46144-1794836816212432000-0/` 和 `target/xtask-42623-1794836826962268000-0/`。

本批共 7 次无窗口启动，单次上限 60 秒，累计 VM 与回收用时 77.430 秒，从首次编排到 AT07 完成约 234 秒。9 张专用 1 GiB 稀疏 raw 和 17 份 FAT 实占 97,845,248 字节，其余运行目录文件实占 510,058,496 字节。7 个 VM、16 个具名任务容器和 14 个私有套接字目录均已核对回收。T15 对应的 AT08 与 AT12 子项本地通过。

### 2.38 T16 预览与分页实际验收

2026-11-24，在本地 `dev` 的 `6386f89` 加工作树验收入口上运行。沿用 `nightly-2026-10-13`、QEMU `11.1.2`、`pc-q35-11.1`、TCG、1 vCPU / 512 MiB 与清单固件。普通 release ELF 的 SHA-256 为 `e6193024159cb4e73ddc536fc7968362b27d3ef9b632a7ffde45d29711dd0397`。入口见[开发规范](standards.md#t16-预览与目录分页入口)，完整运行记录在 `target/xtask-28642-1795519395173822000-0/`。

| 核对对象 | 实际结果 |
| --- | --- |
| 文件区与终端分页 | 文件区经方向键滚动至首页第 200 项，点击 Next 后只剩 `p200.txt`，按 Enter 读到 `entry 200`。文件区原始名称与终端 `ls`、`ls --next` 的 200 + 1 项逐条匹配夹具，顺序、页边界、终端路径、字节数、启动身份与代次均符合预期。 |
| 文本与非文本 | 普通短文本完整显示。长文本在第 65536 字节处截入“根”的首字节，结构化结果保留 65535 字节完整文本前缀，标记采样长度 65536 和截断。End 显示样本末行 `END`，Home 恢复原帧。含零字节与非法 UTF-8 的两个三字节文件分别返回 `Binary` 和 `InvalidUtf8`，界面有各自的文字提示。 |
| UTF-8、操作与焦点 | 文件区用鼠标按钮或 Enter 打开预览，Esc 返回文件区，最初输入的 `pwd` 草稿可继续提交。两个相同的显示路径 `/data/?.txt` 对应 `甲.txt` 和 `乙.txt`，实际内容分别为 `first original` 和 `other original`。串口终端以原名提交两条预览命令。六种样本及末页文件在两种入口的内容均匹配独立预期，14 次读取各有本次启动的独立操作 ID。 |
| 屏幕 | 12 张 guest 帧通过独立像素检查，并与宿主按实际输入轨迹重放的画面逐像素一致。另按锁定字体的 10×20 BDF 字形从 8 张实际帧核对了 15 行文字，包括截断提示、样本末尾、两个编码提示与两个同占位文件的正文。 |
| 电源与独立读盘 | 关机操作序号为 20。QMP 收到 `guest-shutdown`，QEMU 自然退出为 0，耗时 13.322 秒。此后 mtools 读回 201 个路径和各自的全部字节，`fsck.fat -n` 返回 0。DATA 外字节与源盘一致，只读启动前后整盘 SHA-256 均为 `cc3aae1c2d51be66e44feda02d0a68e01f4908f844c3768acb30094288e49f34`。 |

首次 T16 运行在首页滚动时停止。QMP 一批发出四次扩展方向键，guest 记录了三次，验收在等候第四次时超时。失败材料保存在 `target/xtask-22601-1795519207016189000-0/`。复验改为每批最多两次并同时等候行号与释放回执；串口轮询只消费完整行，可正确处理尚未写完的 UTF-8 字符。AT07 随后以同源码的 `boot-test` 内核单独复验，6 张帧的独立像素与宿主重放通过，详情开启、关闭与焦点切换正常，只读整盘摘要一致。该用例由宿主回收，记录在 `target/xtask-33109-1795519460141479000-0/`。

本批三次无窗口运行累计 VM 与回收耗时 27.721 秒。五张稀疏 raw 和七份 FAT 实占 43,220,992 字节，三个 VM 运行目录的其他文件实占 367,882,240 字节。三个 QEMU 进程、六个任务容器和六个私有套接字目录均已核对回收。盘、截图、输入轨迹、运行日志与独立 FAT 输出保留在上述忽略目录。AT10 和 AT11 的目录分页子项本地通过。

### 2.39 T17 输入历史、表格与堆峰值实际验收

2026-11-24，在本地 `dev` 的 `b52c33e` 加工作树验收改动上运行。沿用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、清单固件与离线制盘镜像。AT06 使用 `boot-test`。双会话验收使用普通 release ELF，SHA-256 为 `8420365766506131b79869bb311cb8e0cc6eb82dee018c4a4b3e2cdd54df415f`。输入从私有 COM1 和 QMP 驱动的 PS/2 设备进入。[T17 验收入口](standards.md#t17-双会话历史表格与堆峰值入口)

| 核对对象 | 实际结果 |
| --- | --- |
| AT06 边界与副作用 | 串口收到并确认 8295 字节。图形按 guest 解码记录重建同样的命令字节。4096 字节整行创建带空格名称的文件，4097 字节整行被丢弃，后续读取得到 4074 个原始正文字符。与宿主比对 8 条结构化回复，独立 FAT 只读回预期文件。两例按既有契约由宿主回收。 |
| 输入历史与会话隔离 | 双方先提交 4095 字节，再用各自的回看与编辑入口提交 100 条不同的 4096 字节原文。串口还在 4095 字节后追加两字节的 `é`，拒绝整行并恢复。按各次实际回执读回串口的 100 条原文。图形端第 101 次满长提交为补足空格的 `history`。快照逐项核对 ID 和原文，排除已淘汰的最旧满长项。两端不同的填充内容可区分串话。固定 US 104 键盘在 QEMU 中输入 ASCII，多字节图形编辑另由宿主向共享工作台投递文本事件验证。 |
| 显示、快照与焦点 | 1440 × 900 双面板显示 `Truncated: 512 rows`，切到单面板显示 `Truncated: 64 KiB`。从 guest PPM 对照锁定 10×20 BDF 的完整提示字形。PageDown 改变输出像素；PageUp、点击 Down、切换宽面板后仍在草稿 `pd` 中间插入 `w`，提交得到 `/data`。输入环继续淘汰后重选旧快照，包含首条历史记录的输出区域与之前同一滚动位置逐像素一致。 |
| 清屏、续页与操作 | 第二次启动单独读取串口历史回复。在图形端与串口端分别执行 `ls`、连续两次 `clear` 和 `ls --next`。每次清屏各有一条确认，末页只含一字节的 `p200.txt`。各自用原列表的完整操作 ID 执行 `explain`，均返回对应的成功 List 记录。 |
| 同时存活的内存 | COM1 和工作台实际各申请 101 页，两环合计 808 KiB，独立于内核堆。文件区保留 200 项目录页、详情保留 65536 字节文件预览，图形历史快照的原文合计 409600 字节。创建快照前的分配器累计峰值为 214928 字节，创建后的帧记录存活量 627248 字节，峰值升至 **630264 / 1048576 字节**。该数值对应本次负载，包含分配器计量的瞬时分配。 |
| 关机与读盘 | 两次 T17 启动均收到 QMP `guest-shutdown`，QEMU 自然退出 0，用时分别为 41.822 秒和 17.622 秒。每次关机后整盘 SHA-256 均为 `e1e5e52e4830cf520c54749d728244f6ea5705d027695c643bb6e50ce26e44ca`。末次独立读回 201 个文件及其完整字节，`fsck.fat -n` 返回 0，DATA 外字节与源盘相同。 |

最终双会话与恢复运行的输入、7 张屏幕帧、分配器读数及读盘材料保存在 `target/xtask-63459-1795523905660255000-0/`。两份串口日志分别为 1688420 和 1243893 字节。第一次把所有步骤排在同一启动内时，详情查询未能在 60 秒内完成。工作负载拆分后先在 `target/xtask-56338-1795523739582617000-0/` 通过，再补了最后一个串口槽位和旧图形快照的像素对照。早期 AT06 图形输入有两次达到 60 秒，分别停在 7743 及 6123 个文本事件。验收改为增量读取完整串口行，每批最多八个同键 make 事件，按实际解码数再发送下一批，并在末尾核对释放。单次时限、队列和日志上限沿用原值。

最终 AT06 串口与图形材料分别在 `target/xtask-68202-1795523995878303000-0/` 和 `target/xtask-68201-1795524032685901000-0/`。两次使用相同的 boot-test ELF（SHA-256 `5e75a1188ac02d84ff93382aadee523a46dac2ec963ba80eb71086c2e71c49f7`），QEMU 分别运行 16.142 秒和 35.492 秒。两份串口日志分别为 769609 和 980055 字节。独立读盘均确认唯一的 `at06 note.txt` 原文。常规宿主 149 项通过，记录在 `target/xtask-68813-1795524006167629000-0/`。格式、宿主与裸机检查及严格 Clippy 记录在 `target/xtask-68812-1795524006166850000-0/`。

含三次超时及补验，本轮 9 个 VM 运行目录共 11 次无窗口启动，QEMU 含回收累计 412.283 秒。18 张专用稀疏 raw 实占 88.22 MiB，24 份 FAT 实占 70.69 MiB，运行目录中其余文件实占 1568.32 MiB。11 个 QEMU PID 均已退出，18 个命名容器全部回收，20 个私有套接字及父目录均已移除。测试盘、成功与失败日志及屏幕帧保留在忽略的 `target/` 下。

### 2.40 T18 结果定位与同盘重启实际验收

2026-11-24，以本地 `dev` 的 `4319e89` 加工作树中的自动验收改动运行 `xtask demo --timeout-secs 60`。普通 release 内核 SHA-256 为 `00848f668a16bccecfb1f8fd044c74ce2b3e442953e0837cb39450dd50817058`。沿用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768 与清单固件。完整记录在 `target/xtask-22172-1795526302234220000-0/`。[自动验收入口](standards.md#t18-自动演示与独立读盘)

| 核对对象 | 实际结果 |
| --- | --- |
| 创建、复制、改名与定位 | 文件区新建 `/data/work` 并查到成功的持久化记录。图形终端创建的 `hello.txt` 在同名写入被拒后仍可复制。把复制件从 `archive/temp.txt` 改名为 `archive/kept.txt`，从回复点击 Locate 后，文件区进入子目录末页并选中唯一的第 201 项。 |
| 预览与双向联动 | 按 Enter 在文件区读到 16 字节的 `hello RadishRoot`。预览读取序号为 12，文件区与终端详情均指向原改名操作 `40eebe3e25dc5a146525ae8300948f51:9`。提交原有草稿 `pwd` 得到 `/data`，点击 To terminal 并再次提交才得到 `/data/archive`。 |
| 旧引用与删除 | 在原复制快照上定位已改名的路径，屏幕显示 `Locate: original path is gone.`。以相同字节重建同路径后再次选回原快照，出现 `Stale reference. List again and reselect.`，焦点停在 Locate。显式同步目录后，`rm temp.txt` 的目标为 `/data/archive/temp.txt`。 |
| 关机与独立 FAT | 两次均收到 QMP `guest-shutdown`，QEMU 自然退出 0，耗时分别为 19.062 秒和 11.167 秒。首启后 mtools 核对 `archive`、`work` 两个目录和全部 203 个文件的精确路径与字节，已删文件消失。`fsck.fat -n` 返回 0，DATA 外字节与源盘一致。独立清单、文件和 FAT 检查输出在本轮 `fat-tools-22172-1795526345884299000-9/output/`。 |
| 同盘只读重启 | 重启后的根目录列出两个目录及两个文件。首启写入操作返回 `ForeignBoot`。在终端第一页点击 `p001.txt` 并定位选中，原终端继续 `ls --next` 得到末页唯一的 `kept.txt`，再次定位并预览得到相同正文。读取已删路径返回 `NotFound`。只读启动前后整盘 SHA-256 同为 `4b98f6700bb226dac8aa1e13e2301ebda3a879c7444a4da3766aef19ccf83290`。 |
| 屏幕 | 两次启动分别取得 13 和 9 张实际 PPM，独立画面检查通过，损坏指针像素的对照均被拒。文件名、两种失效提示与两次预览正文另外按锁定 10×20 BDF 核对字形。 |

首轮在重启后点击了第一条记录的折行，验收在预期的第二项与实际选区不符处失败，记录在 `target/xtask-99841-1795525967177472000-0/`。随后改为在 guest 屏幕帧中识别唯一的 `p001.txt` 字形并点击，屏幕与选区断言通过，记录在 `target/xtask-12678-1795526185902880000-0/`。最后补入文件区建目录及其读回，使用新专用盘完整复跑。最终的 156 项宿主测试、AT06 定向宿主验证和格式、宿主与裸机严格静态检查分别见 `target/xtask-22173-1795526302236205000-0/`、`target/xtask-22174-1795526302232407000-0/` 和 `target/xtask-22175-1795526302230363000-0/`。

三轮共 6 次无窗口启动，VM 累计 90.898 秒。6 张稀疏 raw 和 12 份 FAT 实占 73,285,632 字节，三个运行目录中其他文件实占 428,544,000 字节。已核对 6 个 QEMU PID 退出、12 个任务容器及 12 个私有套接字目录回收。专用盘、帧和日志保留在上述忽略目录。此次覆盖 AT08、AT10 及 AT22 的 M2 范围，事件缺口恢复与记录淘汰由 T22 验收。

### 2.41 T19 查询管道实际验收

2026-11-30，从本地 `dev` 的 `c52ffc3` 构建普通 release 内核，以工作树中的 T19 编排运行 `xtask test --vm --workbench-queries --timeout-secs 60`。两轮内核 ELF SHA-256 均为 `831917a29a540bcb6ef15491f2dea55e6bd3fcf6caded5850aa9f997620ef3e9`。沿用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768 与清单固件。最终记录在 `target/xtask-69708-1796038161647681000-0/`。[验收入口](standards.md#t19-共享查询预检与执行)

| 核对对象 | 实际结果 |
| --- | --- |
| AT09 查询行为 | 图形键盘与 COM1 的共同样本均由宿主按独立期望核对。`help` 返回 8 条修改命令及布尔列，无服务操作 ID。数值升降序均将 `null` 置后，等值的 `b.txt`、`a.txt` 保持顺序。未知列、类型错误及管道内修改命令返回具体阶段与标记，操作 ID 连续性确认预检拒绝期间无服务调用。 |
| AT11 查询子项 | 两个会话全局排序 201 个 `archive` 项，首位是末页的 `kept.txt`，原会话随后用 `ls --next` 读回同一末项。工作台从 1001 项中筛出完整 1000 行，未筛选的查询返回 `RowLimit` 与 `observed=1001`，没有表格。之后 `pwd` 和输入编辑恢复正常，COM1 共收到 431 个逐字节回执。 |
| 屏幕与堆 | 7 张 1024 × 768 PPM 通过独立像素检查和宿主逐像素重放，损坏指针像素的对照全部被拒。`t19-query-memory.json` 记录首帧堆峰值 8488 字节，查询后及正常关机前峰值同为 161184 字节，固定上限 1048576 字节。 |
| 正常退出与独立 FAT | QMP 收到 `guest-shutdown`，QEMU 自然退出 0。启动前后只读 DATA 整盘 SHA-256 同为 `bcf0bf4b9352ece79ff644b3c94a3a0025e7ee42e13111d2b0be5761aebc34f8`。独立 mtools 核对 1206 个文件的原始路径与字节及 5 个目录，`fsck.fat -n` 返回 0，DATA 外字节与引导源盘一致。 |

首轮在第一个千行查询执行期间触及编排的三秒按键等待，宿主回收 guest，记录在 `target/xtask-68341-1796038038733920000-0/`。复验将回车的按下和释放一起投递，使用原整机截止时间等待千行查询完成。容量边界在工作台复验，共同查询样本仍在两端执行。精确 JSON 字节边界、后页失败和分配失败的证据来自宿主测试。

两次无窗口启动的 QEMU 进程分别为 69146 和 70442，含回收耗时 26.501 秒与 49.519 秒。四张 1 GiB 稀疏 raw 及三份 FAT 实占 39.84 MiB，其他产物实占 240.63 MiB。进程退出见运行日志，已核对五个任务容器和四个私有套接字目录均已回收。保留两个运行目录中的盘、日志、截图及校验报告。

### 2.42 T20 系统状态与对象实际验收

2026-11-30，以 `dev` 的 `42d7e96` 加本批工作树中的 T20 实现构建普通 release 内核。两轮 ELF SHA-256 同为 `bbf578fff29231c847d75d4fc653192e094a1b77377067291597ce9846446b30`。使用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768 与清单固件。最终双场景记录在 `target/xtask-2902-1796039374854912000-0/`。[验收入口](standards.md#t20-系统状态查询与-at24)

| 核对对象 | 实际结果 |
| --- | --- |
| 系统与分配器 | 工作台与 COM1 的 `system` 和 `inspect system` 返回相同版本和当次启动身份。`memory` 的可用帧总量 467292160 字节、纳管量 466636800 字节、绘制阶段已分配量 5058560 字节与运行时记录一致。`heap` 分母固定为 1048576 字节，查询所得占用处于实测计量范围。两场景的图形帧堆峰值分别为 13616 和 11656 字节。 |
| 健康只读 DATA | 磁盘为 1073741824 字节，DATA 卷为 938458624 字节，两者显示只读且支持 flush，卷状态为 `ready`。列表操作成功，写请求在 `Validate` 阶段返回 `ReadOnly` 且无副作用。两端和 Details 核对原操作。QMP 收到 `guest-shutdown`，QEMU 自然退出 0。独立 mtools 读回合成 `seed.txt`，`fsck.fat -n` 返回 0。 |
| 可写设备与离线 DATA | 在任务专用副本中将主、备 BPB 的扇区大小清零后启动。块设备仍报告可写，DATA 卷报告 `offline`，`failure_operation` 关联启动时第一笔 `List` 的 `Mount / Corrupt`。再尝试 `ls` 返回 `Offline`，之后查询仍可用。工作台从 `inspect volume` 打开的 Details 和两端 `inspect operation` 均保留原记录。由宿主在诊断完成后回收。 |
| 画面与输入 | 两场景各保存 5 帧 PPM 并通过独立像素与损坏指针对照检查。健康盘的初始、磁盘、卷和详情 4 帧与宿主重放逐像素一致。两场景依次核对 COM1 的 263 和 210 个逐字节回执。 |
| 磁盘摘要 | 健康盘前后均为 `fd248bdf569bab896ed3c04dda0169cf3666b6e6786685822c838dae9776d94b`，故障盘前后均为 `b209c6a26107b680f4d944801cf0f7397e8717bac6afff187db3d23402ac7c18`。两盘 DATA 外字节均与引导源盘一致。 |

首轮健康盘正常关机后，校验器发现工作台 Details 单独消耗了 Shell 命令编号，运行目录为 `target/xtask-1488-1796039294089825000-0/`。复验分别断言命令回复和详情回复的序号，完整执行两种盘状态。三次启动的 QEMU PID 为 2509、3710 和 3883，累计 49.074 秒。6 张 1 GiB 稀疏 raw 与 3 份 FAT 实占 42.97 MiB，其他产物实占 217.96 MiB。进程退出见运行日志，五个任务容器和六个私有套接字目录均已核对回收。

### 2.43 T21 写入失败与部分修改实际验收

2026-11-30，以 `dev` 的 `d5cf394` 加本批 T21 工作树构建。沿用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768 与清单固件。最终运行目录为 `target/xtask-18701-1796041154816355000-0/`。普通 release ELF 的 SHA-256 为 `ce46b4410215a67b6330643b1831231480308d5c7f3b685129afb418edc11464`，boot-test ELF 为 `2bc85df567297fbcad615bed499597b23ac190496491174eec2e3dc447aaf7bb`。四个场景各有独立 DATA，保留启动前后摘要。[验收入口](standards.md#t21-写入失败与独立读盘)

| 场景 | guest 的失败阶段、进度与状态 | guest 退出后的独立读盘 |
| --- | --- | --- |
| 近满卷新建复制 | 普通内核在 `Copy` 停下，最后完成 `Create`，已接受 512 字节。目标和持久化均为 `unknown`。首错为 `ResourceLimit / Budget`。 | 两份 FAT 的空闲簇数都从 1 降至 0，原空闲簇保留源文件前 512 字节。`failed.txt` 仍声明零长度。`fsck.fat -n` 返回 1 并报告未引用簇。 |
| 显式覆盖中途写入故障 | Stream 在复制的第二组写入注入失败。首错为 `Copy / Io / InjectedWrite`，最后完成 `Truncate`，已接受 4096 字节。目标和持久化均为 `unknown`。 | `replace.bin` 仍可按原目录项声明的 20 字节读出，内容已变为源文件前缀。`fsck.fat -n` 返回 1，报告 dirty bit。 |
| 文件同步故障 | 首错为 `FileSync / Io / InjectedWrite`，最后完成 `Write`，已接受 7 字节。目标和持久化均为 `unknown`。 | `failed.txt` 仍声明零长度。`fsck.fat -n` 返回 1。 |
| 最终设备 flush 故障 | Stream 在最终 flush 边界注入失败。首错为 `DeviceFlush / Io / InjectedFlush`，最后完成 `Unmount`，已接受 7 字节。目标为 `present`，持久化为 `unknown`。 | `replace.bin` 可读出 `revised` 的 7 字节，`fsck.fat -n` 返回 0。这是退出后盘面观察，断电持久性待后续验收。 |

每例的立即失败回复、工作台 Details 和 COM1 的 `inspect operation` 均保留原操作 ID、首错和部分修改。每例核对 53 个 COM1 字节回执及 4 张 PPM 的尺寸、指针、背景和标题字形。目录代次到 1，文件区保留原变更来源并显示刷新失败。`shutdown` 和 `reboot` 均在 `Validate` 返回 `Offline`，随后卷查询仍能读到原失败 ID。四个进程均在收集诊断后由宿主回收。无关文件一致，DATA 外字节一致。满卷夹具确认了盘面耗尽，guest 的扫描预算先结束，未观察到库返回 `NoSpace`。本批覆盖 T21 对应的 AT12、AT13、AT14 子项。

首轮运行目录为 `target/xtask-14121-1796040990233673000-0/`，在覆盖场景发现预设的读盘失败与实盘可读 20 字节不符。复验校验原目录项长度以及实际替换的前缀。两轮共 6 次启动，QEMU PID 为 16395、17591、21182、21569、21877 和 22179，累计 53.722 秒。12 张 1 GiB 稀疏 raw、18 份 FAT 和两个零分配填充源实占 257.09 MiB，其他运行材料实占 417.40 MiB。运行日志确认进程均已回收，并核对了 22 个任务容器和 12 个私有套接字目录的清理。

### 2.44 T22 事件缺口与操作记录实际验收

2026-11-30，以 `dev` 的 `d5cf394` 加 T21、T22 工作树构建。沿用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768 与清单固件。最终运行目录为 `target/xtask-37873-1796042184795071000-0/`。boot-test ELF SHA-256 为 `c7601901e07028b0cf2509a97c14b86af7fe32ea3121ab6f000833ac61151b2f`，普通 release ELF 为 `e3dfd84e3900e9a7bee6baa949d7b31f5897614bf232eaa06563aca1c9f50e13`。[验收入口](standards.md#t22-变更缺口操作记录与启动身份)

| 核对对象 | 实际结果 |
| --- | --- |
| 变更缺口 | 首启只暂停工作台订阅。COM1 正常提交重命名、删除、同路径重建及 30 个新建。32 条变更历史无法覆盖从 0 到 33 的全部代次。文件区发出独立查询 `:37`，从第一页恢复预期的 31 项，未关联某次修改为更新来源。原 `ls` 快照仍为代次 0，`Locate` 的实际字形显示引用过期。详情仍能查回原 `:3`，草稿 `pwd` 正常提交。 |
| 记录与阶段事件 | COM1 在第 256 条返回 ID `:1` 至 `:256`，淘汰数 0。第 257 条后返回 `:2` 至 `:257`，淘汰数 1，`:1` 返回 `OperationEvicted`，`:258` 此时返回 `OperationUnavailable`。仍保留的 `:2` 详情报告阶段事件已淘汰，事件列表为空。工作台随后执行旧引用定位，再核对 256 条记录、累计淘汰数 2 及可见的淘汰提示。首启共核对 258 个 COM1 回复和 3639 个逐字节回执。 |
| 关机与同盘重启 | 两次 QMP 均收到 `guest-shutdown`，QEMU 自然退出 0。首启退出后通过 mtools 和 `fsck.fat -n` 核对 31 个文件和精确字节。DATA 外字节与源盘一致。次启普通内核从只读 DATA 读出 `seed.txt` 的 `after`，旧启动 `:3` 返回 `ForeignBoot`，当次启动 `:3` 返回当前读取记录。只读启动前后整盘 SHA-256 均为 `c99491e0814f534b081893ba012223679fa3c84f87118f37b87692562073df5a`。 |
| 画面与堆 | 最终首启 6 张、次启 3 张实际 PPM 通过通用像素检查，过期引用另核对固定字体字形。首启和次启工作台帧的堆峰值分别为 146624 和 76920 字节。宿主另用长路径验证 128 KiB 容量上限和电源记录保留。 |

首轮 `target/xtask-31154-1796041950764351000-0/` 在详情按 Esc 时清空草稿，随后验收等待空行提交而失败。第二轮 `target/xtask-34579-1796042090088727000-0/` 的首启完整通过，次启因点选上一条结果后焦点留在该按钮而未提交关机。最终首启用详情的关闭控件保留草稿，次启采用纯键盘路径。三轮共 5 次启动，QEMU PID 为 33236、37096、37792、40439 和 41107，累计 70.645 秒。9 张 1 GiB 稀疏 raw 与 8 份 FAT 实占 52.95 MiB，其余材料实占 579.29 MiB。运行日志确认进程回收，11 个任务容器和 10 个私有套接字目录均已核对清理。本批覆盖 T22 对应的 AT11、AT22 子项。

### 2.45 T23 块请求超时与 DMA 实际验收

2026-11-30，以 `dev` 的 `87bfbef` 加 T23 超时工作树构建。沿用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768 与清单固件。最终运行目录为 `target/xtask-54559-1796043072367366000-0/`，boot-test ELF SHA-256 为 `7dc121fcec52c8367065a34f83a565262b74a50eb0ae2934ff90703546671482`。[验收入口](standards.md#t23-块请求超时与-dma-隔离)

| 核对对象 | 实际结果 |
| --- | --- |
| 请求与隔离 | 两例从工作台 `sync` 发布真实的 VirtIO flush，通过适配器隐藏 used 完成观察。两次均在 2000000000 ns 的 HPET 边界报 `BLOCK_TIMEOUT`。隔离时两个共享记录、两个队列分配均在，提前释放共享和分配的尝试都被拒。 |
| 确认复位 | 设备状态读回为零且 PCI bus master 已关闭后，共享和分配归零，未回拷部分数据。工作台在等待期间接到宿主送出的一个键，退出等待后保留草稿并可提交 `system`。卷查询返回 `offline` 和原操作 ID，`ls` 被拒为 `Offline`，`shutdown`、`reboot` 仍受已有的 `ShuttingDown` 门禁。工作台和 COM1 取回同一笔 `DeviceFlush` 失败，最后完成 `Unmount`，持久化未确认。 |
| 复位无法确认 | 第二例隐藏复位状态确认，独立的轮询预算于 90222000 ns 先耗尽。来宾保留两个共享记录与两个队列分配，记录原 `BLOCK_TIMEOUT` 和复位的 `BLOCK_POLL_BUDGET` 后受控停止。没有发布离线恢复或成功回复。 |
| 磁盘与图形 | 最终两例共 7 帧通过尺寸、标题字形、指针及损坏像素对照。两次共享同一任务专用只读 DATA，前后整盘 SHA-256 均为 `d8b59740022c0c6761921c45ab7317a5eb0696ad8eee97a96cb964366babac21`。宿主回收后，mtools 与 `fsck.fat -n` 确认夹具和 FAT 正常，DATA 外字节一致。 |

首轮 `target/xtask-48693-1796042900872545000-0/` 在一次批送完整命令时丢失 PS/2 尾部事件。第二轮 `target/xtask-52335-1796042998627364000-0/` 核对到既有电源门禁为 `ShuttingDown`，修正验收预期。最终使用等待中送入单键、取得实际草稿后续输的路径。超时专项三轮共 4 次启动，QEMU PID 为 50667、54334、57373 和 58082，累计 85.646 秒。10 张 1 GiB 稀疏 raw 与 8 份 FAT 实占 52.53 MiB，其他材料实占 558.03 MiB。四个进程均已回收，11 个任务容器和 8 个私有套接字目录均已核对清理。本节覆盖 AT16 的请求超时和 DMA 隔离子项，复制期间的状态查询和 M4 时延验收另取证。

同一 boot-test ELF 的 `xtask test --vm --storage-only --timeout-secs 60` 通过 7 个 T04 场景。写入、最终 flush、同盘重启和独立整盘对比均通过。GPT 主表损坏降级只读，双表无效和有效副本冲突分别拒绝。旧超时注入仍以 `BLOCK_POLL_BUDGET` 隔离停止，缺少 flush 的路径仍拒绝。证据在 `target/xtask-58181-1796043135426416000-0/`。7 次启动累计 16.848 秒，QEMU PID 为 59433、59658、59861、60118、60371、60626 和 61242，均由宿主回收。12 张稀疏 raw 和 8 份 FAT 实占 60.19 MiB，其余材料实占 216.38 MiB。8 个任务容器已核对回收。这一轮验证块层 GPT 行为，AT15 的工作台查询矩阵仍待收口。

### 2.46 T23 复制协作与双端查询实际验收

2026-11-30，以本地 `dev` 的 `5a199c1` 加本批复制协作工作树构建普通 release 内核。使用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768 与清单固件。最终记录为 `target/xtask-75777-1796044119018416000-0/`，release ELF SHA-256 为 `fe5158621d7f395f2d43e300bd612d3ddce9e033e6bd0ebcea5e82dcc57c2724`。[验收入口](standards.md#t23-复制协作与状态查询)

| 核对对象 | 实际结果 |
| --- | --- |
| 工作台发起复制 | `cp source.bin clone.bin` 的原操作为 `:3`。工作台在复制完成前执行 `system`，以命令序号 2 返回查询，复制以原序号 1 返回终态。COM1 查到同一原操作为 `Running / Copy`，已接受 245760 / 2097169 字节，持久化未确认。COM1 的 `ls` 返回 `Busy`，无操作 ID。工作台在此期间显示代次 0 的原目录，成功后才刷新为代次 1。 |
| COM1 发起显式覆盖 | `cp --overwrite source.bin clone.bin` 获得原操作 `:5`。工作台的 `operations` 在覆盖完成前读到该操作已接受 303104 字节。文件区在复制期间仍显示代次 1，成功后用原操作刷新到代次 2。COM1 以原命令序号 3 返回覆盖成功，复制字节数为 2097169。整轮 COM1 共 92 个字节回执。 |
| 独立证据 | 正常关机有 QMP `guest-shutdown` 与自然退出码 0。mtools 逐字节核对两个 2097169 字节文件，`fsck.fat -n` 返回 0，DATA 外字节一致。整盘 SHA-256 从 `801702e6b7fca35bb8cc17a24a48633dc4f5c467fb8a1780e18d2c14ca14cc49` 变为 `e5b852c4700ef87571687b4f2b13272bb4c77b3ac45c1b508a7d42974c434f5f`。6 张实际画面通过像素检查，工作台帧堆峰值为 70224 字节。 |

首轮 `target/xtask-70925-1796043910079278000-0/` 通过工作台复制与双端查询。加入 COM1 覆盖后的 `target/xtask-73321-1796044038395247000-0/` 一度读到仍有效的上一代列表并提前检查新代次，复验改为明确等待代次 2，再检查真实刷新来源。三轮共 3 次启动，QEMU PID 为 71668、74507、76590，累计 24.885 秒。6 张 1 GiB 稀疏 raw 与 5 份 FAT 实占 64.09 MiB，其他材料实占 316.59 MiB。进程、8 个任务容器和 6 个私有套接字目录都已核对回收。本节证明复制期间的输入与查询，完整 AT18 时延按 M4 固定负载测量。

同一 release ELF 通过 3 个 T15 和 4 个 T21 QEMU 回归，boot-test ELF SHA-256 为 `5f540805c4d6c519ec64497d9ef223ca8d99169039aadc8ed7ccf60aedfd0253`。T15 核对图形复制、取消、显式覆盖、只读重启及覆盖中途故障，证据在 `target/xtask-81228-1796044326053302000-0/`。T21 重新核对近满卷、覆盖中断、文件同步和最终 flush 的第一错误、部分写入、关机拒绝与独立 FAT 读盘，证据在 `target/xtask-81224-1796044398363915000-0/`。首次 T15 验收 `target/xtask-77388-1796044163505362000-0/` 在文件区新建副本仍在执行时检查了旧列表。共享等待入口补验目标代次，保留对实际刷新来源、选择与盘面的核对。两组回归含首轮失败共 8 次启动，累计 101.937 秒。14 张稀疏 raw 与 27 份 FAT 实占 227.625 MiB，其余材料实占 491.641 MiB。进程均已回收，26 个任务容器与 16 个套接字目录均已核对清理。

### 2.47 T23 GPT / FAT 故障查询实际验收

2026-11-30，以本地 `dev` 的 `1bae0c2` 加本批工作树构建普通 release 内核，验收所用的实现随后提交为 `8ec9976`。沿用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768 与锁定固件。最终记录为 `target/xtask-9013-1796045557738508000-0/`，release ELF SHA-256 为 `bd094bfd55f5fe884e8e03bcfaeb47ec2adc146ad75bc7d8670e3e840e978294`。[验收入口](standards.md#t23-gpt--fat-故障查询)

| 损坏范围 | 工作台与 COM1 的实际结果 | 独立验证 |
| --- | --- | --- |
| 主 GPT CRC | 分区身份来自有效备表，卷查询返回主副本 `header-crc`、备副本为空。两端可列出种子文件，写入在 `Validate` 返回 `ReadOnly`。 | QMP 确认正常关机。mtools 独立读回 30 字节种子文件，`fsck.fat -n` 通过。 |
| 主备 GPT CRC | DATA 无可核验布局，磁盘与卷枚举为空。设备确认复位后保持双端诊断，文件区 Details、`operations` 与 `inspect operation` 都查回 `:1` 的 `Mount / Corrupt` 及两个 `HeaderCrc`。后续文件和关机请求返回 `Offline`。 | 来宾探测没有读 DATA，宿主回收进程。 |
| 主备 FAT BPB 扇区大小 | 可写设备的磁盘和分区身份可查，卷显示 `offline` 并关联 `:1`。两端查回 `Mount / Fat(Corrupt)`，后续文件和关机请求返回 `Offline`。 | 宿主回收进程，保留损坏 BPB，整盘字节与启动前一致。 |

三例均成功查询系统与内存，盘在运行前后的 SHA-256 各自一致。首轮 `target/xtask-99380-1796045258795789000-0/` 中，可写 GPT 副本的 CRC 在内核探测前恢复为注入前的值，同时暴露了九列表格渲染的旧列数限制。后续将 GPT 两例按只读方式导出，宿主测试单独验证可写块设备上的 GPT 降级写入拒绝。第二轮 `target/xtask-3444-1796045407781254000-0/` 已通过三例。最终候选将无法验证 GPT 布局时的文件区提示改为打开原始错误详情，复验通过并保留 10 张实际画面。

AT15 三轮共 7 次无窗口启动，QEMU PID 为 1422、5272、6225、7092、9792、10116 和 10309，VM 含回收累计 67.796 秒。13 张稀疏 raw 与 8 份 FAT 实占 109.34 MiB。最终及前轮材料保留在各轮的 `steps.txt`、`serial.log`、帧和独立读盘目录。

同一 release ELF 通过 7 个 T04 块层场景和 2 个 AT24 状态查询场景，分别记录于 `target/xtask-10463-1796045621880657000-0/` 与 `target/xtask-12711-1796045729461156000-0/`。T04 覆盖写入、flush、同盘重开、三类 GPT 边界、超时和缺少 flush。AT24 复验实际设备与内存数值、同一原操作详情、正常关机及 FAT 离线。两轮 VM 含回收累计 50.064 秒。共核对本批 16 个 QEMU 退出记录、19 个已回收的任务容器和 18 个已回收的私有套接字目录。

### 2.48 T24 首批主路径重放与单字节反例

2026-12-06 在干净的本地 `dev` 提交 `6bdae9692b7999fbf17e47ce1e91c32c49bdb70f` 上运行。使用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU、512 MiB，以及[仓库引导清单](../../tools/boot/manifest.tsv)锁定的固件和工具镜像。三条命令均以 `env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13` 为前缀。每条命令的参数和子进程退出状态保存在对应目录的 `steps.txt`。

| 命令 | 本次输出目录（相对仓库根） | 时限与实际退出码 |
| --- | --- | --- |
| `xtask demo` | `target/xtask-80692-1796532641215458000-0/` | 每次 VM 最多 60 秒，其他子进程 120 秒。命令返回 0。 |
| `xtask test --host --shell-equivalence` | `target/xtask-80107-1796532632471143000-0/` | 每个子进程 120 秒。命令返回 0。 |
| `xtask test --vm --shell-equivalence --timeout-secs 60` | `target/xtask-89147-1796532715896471000-0/` | 每个子进程 60 秒。命令返回 0。 |

| 同候选产物 | 内核 ELF SHA-256 | 引导盘 `image-*/output/disk.raw` SHA-256 |
| --- | --- | --- |
| AT05 普通 release | `bd094bfd55f5fe884e8e03bcfaeb47ec2adc146ad75bc7d8670e3e840e978294` | `c7ea0a26a670eaf727a4b268067b8943bbb24b7a43a11da3991a6e9081f8a346` |
| AT06 串口 boot-test | `46ba1b28feb4030885d7bfd3a2df6776066941c5f2df5ef8a4a609493327480d` | `a1a4c46c0f7c60e98060733348a435d70f86b702a8a43870716bf8c83f9275d3` |

**AT05 文件、界面与关机。** 首启目录 `boot-80692-1796532660758919000-6/` 的 `serial.log` 中，创建回复（`RR:T10:REPLY`）与详情（`RR:T10:DETAIL`）都指向 `7028c59db21223e15beb1dbbb820f736:3`。同名写入返回 `AlreadyExists`。对应画面为 `demo-automatic-file.ppm`、`demo-original-write-details.ppm` 和 `demo-conflict-details.ppm`，同名 `.steps` 保存键鼠操作。首启 QMP 收到 `guest-shutdown` 并自然退出 0 后，`fat-tools-80692-1796532680147358000-9/output/` 记录 203 个文件和两个目录，逐文件内容及 FAT 结构通过，DATA 外字节与源盘相同。`hello.bin` 是从 `hello.txt` 读出的 16 字节 `hello RadishRoot`。

同盘只读次启目录为 `boot-80692-1796532685608057000-10/`。命令 2 读到相同的 16 字节，命令 3 查询首启操作返回 `ForeignBoot`。对应 `demo-reopened-bytes.ppm` 和 `demo-foreign-operation.ppm`。两次启动各自的 `qmp.jsonl` 均记录 `guest=true`、`reason=guest-shutdown`，QEMU 自然退出 0。只读重开前后 DATA 整盘 SHA-256 均为 `5e1af933b4420931690ba27833c617e4d966876b2235759ab18eef3f82857976`。

**AT06 宿主与串口。** 两个 AT06 目录的 `at06-input.bin` 逐字节一致，均为 8295 字节，SHA-256 为 `90695c3aebf797f60456e8200bfa3d4ecde58ed56a2996555f034aee0d04b4eb`。VM 目录的 `at06-host.log` 和 `at06-guest.log` 各有 8 条 `RR:CONSOLE:REPLY` 和 2 条 `RR:CONSOLE:INPUT_ERROR`。逐项比较通过，包括带空格路径、缺参数、未知命令、4096 字节输入、4097 字节整行拒绝及后续读取。末帧 `RR:T09:RESULT` 报告 8 条命令、5 条操作、1 次变更。宿主在 `RR:T09:STOP` 确认设备复位、bus master 关闭且 DMA 计数为零后回收测试进程。随后 `fat-tools-89147-1796532759341210000-6/output/` 仅列出 `at06 note.txt`，正文恰为 4074 个 `x`，`fsck.fat -n` 返回 0，DATA 外字节一致。

**单字节反例。** 正向 FAT 校验是 AT05 的 `steps.txt` 第 239 号命令，返回 0。两次来宾退出后复制这次校验的 `inputs/`，只将 `hello.bin` 的首字节从 `0x68`（h）改为 `0x48`（H）。重放该命令时使用新容器名、复制的输入和新的空输出目录，沿用原脚本、工具镜像、只读整盘及分区参数。60 秒时限内脚本返回 1，报告 `/inputs/hello.bin hello.bin differ: byte 1, line 1`。两份输入目录逐文件核对只有这一个字节不同，反例再次从 FAT 提取的正文仍为原始 16 字节。完整命令、输出、退出码和两侧字节保存在 demo 目录的 `t24-negative/`。重放反例时另取空输出目录，避免已有提取文件触发脚本的防覆盖检查。

本批 3 个无窗口 QEMU 进程（PID 84890、88639、90212）分别运行 19.013、10.947、19.030 秒，均已回收。7 个任务容器和 5 个私有套接字目录均已核对回收。三个运行目录保留 4 张稀疏 raw、7 份 FAT、22 张工作台 PPM 及日志，合计实占约 545 MiB。图形端的同候选结果见下节。

### 2.49 T24 AT06 图形终端重放

2026-12-06，以同一 `dev` 候选 `6bdae96` 重放，运行前工作区差异仅为首批验收文档。沿用上节工具链与 QEMU 配置，以下命令返回 0，运行目录为 `target/xtask-94870-1796532959395962000-0/`。boot-test ELF 的 SHA-256 与上节串口候选一致（`46ba1b28feb4030885d7bfd3a2df6776066941c5f2df5ef8a4a609493327480d`），本轮图形引导盘 SHA-256 为 `7903ba77700476c0342aa10a7e79374f466b9cdd8ddc6a51ec3214c3cb6631fb`。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-equivalence --timeout-secs 60
```

从来宾 `serial.log` 的 `RR:T10:STEP` 重建了 QMP 驱动的 PS/2 键盘输入。8295 个字节与本轮宿主及首批串口的输入文件逐字节一致。4096 字节的命令成功创建 `at06 note.txt`。逐项核对工作台额外的 3 次只读查询后，8 条用户命令的结构化回复与宿主匹配。

| 图形端操作 | 实际画面与终端状态 | 截图 |
| --- | --- | --- |
| 输入 4097 字节，尝试写入 `overflow.txt` | 草稿停在 4096 字节，结果数为 5。顶部出现红字 `Input rejected: line limit. Enter / Esc clears this line.`。 | `at06-line-limit.ppm` |
| 按 Enter | 输入清至 0 字节，焦点仍在输入框。提示恢复为 `Ready`，结果数仍为 5。 | `at06-line-cleared.ppm` |
| 输入 `cat "at06 note.txt"` | 第 6 条结果显示 4074 字节、偏移 0、已到文件末尾。回复正文与从 FAT 提取的原始字节相同。 | `at06-recovered.ppm` |

原始帧、同名 `.steps` 键盘轨迹及 `workbench-screen-report.json` 均在 `boot-94870-1796532981373604000-4/`。初始及表中三帧通过像素检查和损坏像素负对照。表中三帧另以 `sips -s format png` 从原始 PPM 转出同名 PNG，便于查看。

宿主在图形用例达到终态后回收 QEMU。随后用 mtools 只读提取文件，`fat-tools-94870-1796533021263794000-7/output/paths.txt` 仅列出 `::/at06 note.txt`。`note.bin` 恰为 4074 个 `x`，SHA-256 为 `f75d21c80a8f2c451da685e1fd3660a92e297adb9d8d5decb1d8999b38da90a9`。`fsck.fat -n` 返回 0，DATA 外字节与源盘一致。QEMU PID 96057 在 60 秒时限内运行并回收，耗时 39.584 秒。2 个任务容器和 2 个私有套接字目录已回收。本轮保留 2 张稀疏 raw、3 份 FAT、截图及日志，运行目录实占约 251 MiB。

### 2.50 T24 双会话行编辑与历史重放

2026-12-06，在干净的 `dev` 提交 `e77141c` 上运行。该提交相对候选 `6bdae96` 只增加验收文档。重新构建的普通 release ELF 与第 2.48 节 AT05 的 SHA-256 相同（`bd094bfd55f5fe884e8e03bcfaeb47ec2adc146ad75bc7d8670e3e840e978294`）。使用同一锁定工具链、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU、512 MiB，画面为 1440 × 900。本次引导盘 SHA-256 为 `2cbb4ee8535c14983620e16d893351def6e8cc0057e11652d4d4e731c580c6fa`。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --workbench-history --timeout-secs 60
```

命令返回 0，运行目录为 `target/xtask-98321-1796541292917133000-0/`。两次启动使用同一张只读 DATA 盘。按日志中的历史原文、命令编号、QMP 关机事件及退出后提取的文件复核了以下结果。

| 核对项 | 本轮观察 |
| --- | --- |
| 长行与会话隔离 | 图形终端和 COM1 各提交 4095 字节的行，再各自回看、编辑并提交 100 条不同的 4096 字节原文。COM1 回看 4095 字节原文并追加两字节的 `é` 后，整行被拒，随后仍可回看和提交。两个端点的历史快照各保留 100 条，最旧两条已淘汰。图形预览占用命令号 102，未进入输入历史；图形和串口执行的 `history` 分别以命令号 103 和 102 出现在各自快照末尾。 |
| 草稿、滚动与显示 | 首启在终端草稿 `pd` 的两个字符之间放置光标。滚动、点击和切换面板后插入 `w`，提交 `pwd` 返回 `/data`。实际画面分别显示 512 行和 64 KiB 的截断提示；回看的旧快照在相同视口的像素一致。 |
| 清屏与分页 | 次启两端各自列出首批 200 项，连续两次 `clear` 均得到确认，随后 `ls --next` 只返回一字节的 `p200.txt`。两端分别用自己的完整操作 ID 查回成功的原始 List，图形和串口操作序号分别为 3、5。 |
| 关机与磁盘 | 两次 QMP 均收到 `guest=true`、`reason=guest-shutdown`，QEMU 自然退出 0。首启前和两次关机后的 DATA 整盘 SHA-256 均为 `241ebbc9aef68a5facbc9b262c81de40f1c7b5c4bba12fbbe9cc14160505194c`。mtools 逐文件提取 `a.bin` 的 65536 个零字节及 `p001.txt` 至 `p200.txt` 各一个 `x`。`fsck.fat -n` 返回 0，DATA 外字节与源盘一致。 |

固定键盘在图形来宾输入 ASCII。宿主另以共享工作台文本事件和串口解码器核对多字节边界、行中插删、两端各自淘汰最旧历史及回看后的草稿与光标恢复。以下 4 个定向测试均通过，原始输出保存在本轮目录的 `host-editing-tests.log`。

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 test \
  --locked --offline -p radishroot-kernel --lib --target aarch64-apple-darwin \
  --target-dir target/xtask-98321-1796541292917133000-0/checks -- \
  both_sessions_retain_100_full_lines multibyte_limits_discard_the_whole_command \
  editor_uses_unicode_boundaries_and_restores_draft growing_recalled_input_and_its_draft
```

首启 `boot-98321-1796541311897378000-5/` 与次启 `boot-98321-1796541354555527000-9/` 分别保留 6 帧和 1 帧，以及各自的串口、QMP 日志。首启 `t17-memory.json` 记录每个会话使用 101 个历史页；200 项目录页、64 KiB 预览与 400 KiB 历史快照并存时，堆峰值为 674216 / 1048576 字节。独立读盘位于 `fat-tools-98321-1796541373909936000-14/output/`。两次 QEMU（PID 99277、99752）含回收分别为 40.406、17.247 秒，3 个任务容器和 4 个私有套接字目录均已回收。本轮目录含 2 张稀疏 raw、3 份 FAT 及宿主测试材料，实占约 275 MiB。

结合[主路径重放与单字节反例](#248-t24-首批主路径重放与单字节反例)和[AT06 图形重放](#249-t24-at06-图形终端重放)，T24 的版本重放、结构化回复、时限、失败码、画面及独立磁盘证据已齐，本地验收通过。AT23 本轮覆盖开发候选的重放和反例；安装交付验证归 M5。

### 2.51 T25 AT18 空闲与复制期输入响应

2026-12-06（Asia/Shanghai），在本地 `dev` 的 `edfb8f4` 加 AT18 宿主验收代码上运行。两次启动共用同一份 boot-test ELF（SHA-256 `46ba1b28feb4030885d7bfd3a2df6776066941c5f2df5ef8a4a609493327480d`）、引导镜像及可写 DATA。沿用 nightly-2026-10-13、Darwin 27.0.0 arm64、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768。执行[AT18 测量入口](standards.md#t25-at18-空闲与复制期输入测量)返回 0。宿主 xtask 可执行文件 SHA-256 为 `3d0c55ee0808eefec7a387e949192ca2242a0da06aec9fd8764a73fecc568599`。

| 负载 | 输入样本 | 最短 / P95 / 最长（ms） | 宿主 1 / 5 / 15 分钟负载（启动前 → 退出后） |
| --- | ---: | --- | --- |
| 空闲，可写盘挂载 | 100 | 13.254 / **14.098** / 15.653 | 6.56 / 6.75 / 6.77 → 6.36 / 6.70 / 6.76 |
| 复制 6291473 字节 | 100 | 13.666 / **28.361** / 30.014 | 6.36 / 6.70 / 6.76 → 6.06 / 6.62 / 6.73 |

两次均从来宾 PS/2 收到按下码计至该输入所在帧写完 framebuffer，以 HPET 纳秒值按最近秩取第 95 项。串口原始样本独立重算与两份 JSON 一致。每轮各收到 300 个扫描码字节，丢弃 0，观察到 100 次释放。第二轮串口发起复制，100 个输入帧均关联同一启动身份下的操作 3，首末计时帧分别接受了 45056 和 2285568 字节，目录代次全程为 0。两轮均核对第 99、100 帧的输入行变化和可见的 `source.bin`，复制轮还核对了同帧的 `Copy #3  Copy` 字形。工作台各帧观察到的堆用量最大值分别为 64384 和 66408 字节，分配器峰值分别为 65624 和 67720 字节。采样时 DMA 队列占 2 页，共享页为 0。

串口命令 1 随后返回 `copied`，操作 ID 为 `bdaa465939228baa83bdb5827a4c7d2a:3`，目录刷新到代次 1 并显示新副本。两次 QMP 均确认 `guest-shutdown`，进程自然退出 0。空闲轮前后整盘 SHA-256 均为 `15402cf24cd469b01a16aa57e05227b509095b499181a70331b7f37515996e02`，复制关机后为 `cda1b7b4de311ffda9cb4fa946d529a9756e79a8927c232b4cb2f617cd972238`。mtools 只列出并提取 `source.bin` 和 `clone.bin`，逐文件对照合成夹具均为 6291473 字节，SHA-256 均为 `12f870e31cc539b4bd5b345e19ed3474289f28f3df8752fc107a0a547aa5995a`。`fsck.fat -n` 退出 0，DATA 外字节与源盘一致。

**负载选择与失败记录。** 首轮 8 MiB + 17 字节负载在已接受 7825408 字节后返回 `ResourceLimit / Copy`，原因为 `Stream / Write / Budget`。该卷每次挂载最多允许 100000 次流操作。目录刷新报告失败，初版编排等待目录成功至 60 秒后回收来宾，返回 1。改为显式报告复制失败，并将正式负载固定为 6 MiB + 17 字节，在原预算内完成分块复制。首轮目录为 `target/xtask-24730-1796543119832235000-0/`，两轮的内核 ELF 摘要相同。8 MiB 失败盘与原始串口单独留存。

**留存材料。** 正式测量目录为 `target/xtask-27480-1796543236031077000-0/`，含 `at18-idle.json`、`at18-copy.json`、两套串口 / QMP 日志及六张 PPM。独立提取文件位于该目录的 `fat-tools-27480-1796543279533961000-11/output/`。首轮与正式轮共 4 次启动，PID 26404、26576、28379、28559 均已退出，VM 含回收共 85.603 秒。5 个任务容器及 8 个私有套接字目录均已回收。两轮目录含 4 张稀疏 raw、5 份 FAT，分别实占约 137 MiB 和 172 MiB。另有 `xtask check` 和 `xtask test --host` 记录在 `target/xtask-29002-1796543309971094000-0/`、`target/xtask-29003-1796543309972396000-0/`，178 项宿主测试通过，1 项 AT06 专项按默认配置跳过。

### 2.52 T25 AT17 复制删除循环与资源压力

2026-12-06（Asia/Shanghai），在本地 `dev` 的 AT18 提交 `e65d524` 上增加宿主验收编排。[AT17 入口](standards.md#t25-at17-资源循环与压力验证)使用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB。循环启动的普通 release ELF SHA-256 为 `bd094bfd55f5fe884e8e03bcfaeb47ec2adc146ad75bc7d8670e3e840e978294`，两项运行时压力对照使用的 boot-test ELF 为 `46ba1b28feb4030885d7bfd3a2df6776066941c5f2df5ef8a4a609493327480d`。

**同盘连续循环。** 一次正常启动在同一张可写 DATA 上连续完成 100 组新建副本、读回、删除，共 300 条文件命令。复制、读回和删除分别通过 FAT 后端挂载文件系统。每个副本的 513 个字节与合成预期逐字节一致。串口输入共 5111 字节，包含末尾的 `operations`。初始目录查询是操作 2，随后 200 次自动刷新分别关联到对应的复制与删除操作。独立重查每一页的原始条目，奇数代有源文件与副本，偶数代只有源文件。末次刷新为操作 502、目录代次 200。关机前留存 256 条连续成功记录，淘汰了最早的 246 条，关机为操作 503。

| 观测范围 | 实测结果 |
| --- | --- |
| 相同位置的内存与队列 | 初始已提交目录帧占用堆 63600 字节。256 条操作记录均来自循环后，第 53–100 轮删除并刷新后的堆占用均为 **78080 字节**。末轮删除帧的分配器历史峰值为 82936 字节。每次复制和删除刷新后，待处理标记与活动复制编号均为 0，已分配物理帧字节均为 5058560。串口与工作台的输入历史各预留 101 页。 |
| 绘制 | 按 100 个删除后采样帧的 `elapsed_ns` 重算，最短 13.587 ms、最近秩 P95 14.223 ms、最长 14.336 ms。输入到可见绘制的时延另见[AT18](#251-t25-at18-空闲与复制期输入响应)。 |
| 宿主块设备 | QMP 对可写 DATA（`os`）记录的读 / 写 / flush 次数，初始为 178 / 0 / 0，循环后为 **72416 / 9600 / 1500**。两次后续来宾空闲报告间绘制代次保持 602，第三次 QMP 取数与循环结束时完全一致。 |
| 关机与独立读盘 | QMP 观察到 `guest-shutdown`，进程自然退出 0。独立 FAT 仅列出 `source.bin`，513 字节，SHA-256 为 `967129239107761351e75fc54d050b043d0b89ab606d8e17a0d5f37bff1ef381`。`fsck.fat -n` 返回 0，DATA 分区外字节与原盘一致。整盘摘要由 `1abba64c01b9dc3ab94b4a466038fe97ca61f8a8f0a63026b6c2442dc097ddd9` 变为 `c297804b6da24ec5cdb880f6dd2e79479669e742cc02e489ba5f3c39064f4cd7`。 |

**隔离压力。** 在独立只读场景中向 1 MiB 堆申请 2 MiB、对齐 4096，来宾报告 `ALLOC_FAILURE / allocation` 后受控停机。向 64 项事件队列投递 65 项，有序处理 64 项、拒绝 1 项，来宾继续推进至 READY。另两次普通内核启动使用同一张只读 DATA。200 项目录页、65536 字节预览和 409600 字节图形历史快照共存时，堆用量 671152 字节，峰值 674216 字节。清屏后可续页查回第 201 项，两次正常关机后三处整盘摘要相同，FAT 独立读回 201 个文件。

**证据与反例。** 首轮位于 `target/xtask-35819-1796543943569933000-0/`。补入 QMP 块设备观察后的五次复验位于 `target/xtask-44269-1796544124567970000-0/`，命令返回 0。循环启动子目录 `boot-44269-1796544145005406000-5/` 包含逐轮数值、三个 QMP 计数点、串口与输入原文。独立读盘在 `fat-tools-44269-1796544173225738000-8/output/`，压力场景的内存报告在 `boot-44269-1796544221588157000-17/t17-memory.json`。严格 Clippy 要求以定长数组遍历每组三条回复，调整后在该目录的 `validator-replay/` 用定稿校验器重放原始串口，报告逐字节一致。分别改错第 1 轮一个副本字节、第 90 轮堆用量（增加 8 字节）及末次目录查询编号，均在对应检查处被拒绝。

两轮各启动 5 次，VM 含回收累计 187.866 秒。6 次正常关机、4 次宿主在预期诊断终点回收，16 个任务容器与 12 个私有套接字目录已回收。每轮保留 6 张稀疏 raw、10 份 FAT，两个运行目录分别实占约 267 和 327 MiB（后者含离线反例）。定稿 `xtask check` 与 `xtask test --host` 分别见 `target/xtask-48016-1796544245499769000-0/` 与 `target/xtask-52861-1796544309067363000-0/`。

### 2.53 T25 AT21 同盘关机与隔离中断

2026-12-06（Asia/Shanghai），在本地 `dev` 提交 `569b04f` 上增加[AT21 宿主验收入口](standards.md#t25-at21-同盘关机与隔离中断)。使用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB。21 次启动共用只读 UEFI 引导盘，普通 release ELF SHA-256 为 `bd094bfd55f5fe884e8e03bcfaeb47ec2adc146ad75bc7d8670e3e840e978294`，与 AT17 普通内核一致。

**20 次正常关机。** 只在首次启动前准备 DATA，`cycle.txt` 初值为 32 个 ASCII `0`。每次由 COM1 读回上轮标识，再写入本轮唯一启动标识。20 次均确认同步、设备复位、关闭 bus master 并释放 DMA，然后请求关机。QMP 各记录一次 `guest-shutdown`，QEMU 均自然退出 0。每轮退出后独立检查都只列出两个文件，标识逐字节正确，`source.bin` 的 2097169 字节与合成预期一致，SHA-256 为 `c02e6dc33166975a427205ce85f21819a93e57dbfe24a786250e2ffe06b7e9db`。`fsck.fat -n` 全部返回 0，DATA 外字节与原盘相同。初始整盘摘要为 `a141b7205fb0a5f6e68659a8cb09e91d1c02594403e098b90826107ac69de6b5`，末轮为 `d0684dff6982eb686444b53fcb5e8a691a5e567a0d6bf7057d45291fad728bdd`。

**隔离中断。** 第 21 次使用末轮 DATA 的等摘要副本。来宾执行 `cp source.bin replace.bin`，最后完整帧显示操作 3 已接受 **32768 字节**。复制回复及正常关机请求均未出现，宿主回收该 QEMU 的退出信号为 9。离线观测如下。

| 独立检查 | 本次副本的结果 |
| --- | --- |
| 目录与目标读回 | `mdir` 返回 0，列出 `source.bin`、`cycle.txt`、`replace.bin`。从目标执行 `mcopy` 返回 0，读回文件长度为 **0 字节**。 |
| FAT 诊断 | `fsck.fat -n` 返回 1，报告主备引导扇区在偏移 65 处不同、脏位已置位、11 个未使用簇（45056 字节）。工具以只读模式退出，保留原始盘面。 |
| 磁盘范围 | 副本中断后整盘 SHA-256 为 `e1f8a1a2f32cc045fa7c4f5fa5ac094f19aa1af9a00852def0f6e804a139b573`，DATA 外字节与原盘相同。正常循环盘的摘要再次核对，与第 20 轮一致。 |

**留存材料。** 运行目录为 `target/xtask-65733-1796545310478243000-0/`。每轮启动、QMP 原始事件、串口回复、输入文件、进程退出和 FAT 目录由 `steps.txt` 串联。中断副本的离线结果在 `fat-tools-65733-1796545461056570000-89/output/`，其中 `fsck.txt`、`paths.txt`、`observed-copy.bin` 分别保留检查原文、目录和实际读回。21 次 VM 运行累计 72.740 秒，进程、23 个任务容器和 42 个私有套接字目录均已回收。全目录约 336 MiB，含 3 张稀疏 raw 和 22 份 FAT。

定稿的 `xtask check` 和 `xtask test --host` 分别见 `target/xtask-68698-1796545416523679000-0/` 和 `target/xtask-68697-1796545416521431000-0/`。182 项宿主测试通过，1 项 AT06 专用夹具按既有规则由专项入口运行。新增反例覆盖上轮标识或十六进制字节错误、复制未开始或已结束、目录已换代，以及子进程提前正常退出；测试还核对了信号截断半个 UTF-8 字符时只解析完整串口行并保留原文。M4 的 T25 到此通过本地验收，安装后循环留待 M5。

### 2.54 T26 AT04 运行时故障与非法输入复验

2026-12-06（Asia/Shanghai），在干净的 `dev` 候选 `ebaff37` 上，使用 QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB，单次启动限时 60 秒。[运行时入口](standards.md#t06-异常时钟与循环入口)使用普通 release 内核启动一次，随后用 boot-test 内核运行八个既有用例。两份 ELF 的 SHA-256 分别为 `bd094bfd55f5fe884e8e03bcfaeb47ec2adc146ad75bc7d8670e3e840e978294` 和 `46ba1b28feb4030885d7bfd3a2df6776066941c5f2df5ef8a4a609493327480d`。运行目录为 `target/xtask-23775-1796553920364874000-0/`。

| AT04 检查 | 本次观察 |
| --- | --- |
| 页错误 | 来宾报告向量 14、错误码 0，CR2 等于预期的故障地址。独立解析本次 ELF，确认 RIP 位于 `t06_fault_probe` 起点后 10 字节，符号长度 14 字节。串口以 `PAGE_FAULT / exception` 结束。 |
| 分配失败 | 向 1 MiB 堆申请 2 MiB、对齐 4096，紧急串口记录原请求与上次已提交堆用量，终态为 `ALLOC_FAILURE / allocation`。两个致命场景均未发布 READY，宿主观察到诊断终点后回收进程。 |
| 队列与继续运行 | 投递 65 项，有序处理 64 项、丢弃计数为 1。主循环随后报告 100 次唤醒并达到 READY。普通非法名称对照处理两项，一项非法、一项合法，处理前后设备请求均为 0。 |
| 内存口径 | 从溢出启动的引导内存图独立重算，Usable 帧共 476794880 字节，其中受跟踪 476139520 字节，已分配 1069056 字节，跟踪范围内空闲 475070464 字节。另列未跟踪的 655360 字节，整机状态为 `unknown`。堆作为单独范围报告。宿主定向测试 `memory_unknowns_and_live_scoped_samples_have_distinct_values` 通过，核对命令输出中无采样时的空值与有效采样。 |

用既有 T06 独立读取器复核普通启动及上述四份注入日志，对照本次 ELF 和引导内存图。分别变更内存未知状态、异常向量、分配失败终态、丢弃计数、非法名称后的继续标记，五个反例均被拒绝。原始串口路径、摘要与变更字段见本次运行目录的 `at04-independent.json`。运行时入口还通过了既有双重故障、时钟停滞、块请求超时及缺少 HPET 用例。

**图形工作台。** 从同一候选执行 `test --vm --workbench-equivalence --timeout-secs 60`，两组的 boot-test ELF 摘要相同。QMP 驱动 PS/2 输入 `write bad` 和 `unknown-at06`，命令 2、3 各报 `Arguments` 和 `UnknownCommand`，两者的操作 ID 都是空值。命令 4 随后成功创建文件。另一次超长输入在 Enter 后被清除，命令 6 读回完整的 4074 字节，命令 7、8 仍可查询目录及操作记录。八条用户回复均与宿主轨迹匹配。离线 `mdir` 仅列出 `at06 note.txt`，`mcopy` 读回内容与来宾的十六进制回复及全部预期字节一致，SHA-256 为 `f75d21c80a8f2c451da685e1fd3660a92e297adb9d8d5decb1d8999b38da90a9`。`fsck.fat -n` 返回 0，DATA 外区域保持一致。

图形运行目录为 `target/xtask-26988-1796554033730881000-0/`，内含串口、四张交互截图、QMP 记录及 `fat-tools-26988-1796554086190657000-7/output/` 的原始读盘材料。两组命令均返回 0。共 10 次 QEMU 启动，含回收累计 58.004 秒，均在预期诊断或交互终点由宿主回收。10 个 QEMU 进程、11 个任务容器与 4 个私有套接字目录均已核对回收。两个目录分别实占约 271 MiB 和 251 MiB，含 12 张专用稀疏 raw 和 21 份 FAT。

### 2.55 T26 AT07 工作台交互与控件缺口

2026-12-06（Asia/Shanghai），AT04 验收记录已提交为 `625d924`。从该提交构建，普通 release 与 boot-test 内核的 SHA-256 均与[候选 `ebaff37`](#254-t26-at04-运行时故障与非法输入复验)各自一致。固定 QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB，工作台为 1024 × 768。以下四组 `xtask test --vm` 均返回 0，单次启动限时 60 秒。

| 入口与运行目录（位于 `target/`） | 本次实测 |
| --- | --- |
| `--workbench-layout` · `xtask-30983-1796554266695832000-0/` | 从双面板切到终端铺满，沿 Tab 焦点用 Enter 打开、关闭只读写入失败的原操作详情，再切到文件区铺满、键盘刷新并返回双面板。六张来宾帧与只读盘上的宿主重放逐像素一致。错误文字、焦点边框与面板间距通过独立像素检查，只读盘整盘摘要一致。 |
| `--workbench-previews` · `xtask-32266-1796554312050817000-0/` | 方向键将首页选中行移到索引 199，首个可见行索引为 178。点击 Next 后文件区只有 `p200.txt`，可打开预览。长预览按 End 改变画面，按 Home 恢复原帧。12 张帧与宿主重放逐像素一致。正常关机后独立读回全部 201 个文件，FAT 检查通过，只读盘整盘摘要一致。 |
| `--workbench-transfers` · `xtask-38140-1796554369704660000-0/` | 覆盖 `keep.bin` 时默认焦点为 Cancel。点击对话框外的终端并输入 `x` 后，草稿仍为 19 字节。按 Enter 后，连续两帧（688 → 689）从 `DialogCancel` 回到 `Files`，结果数仍为 9、目录代次仍为 7。随后对另一目标用 Tab 选中 Replace 并确认。正常关机后，独立 FAT 读回 `keep.bin` 的原始 33 字节，`replace.bin` 的 9001 字节与源文件一致。另一次只读重开正常关机，覆盖失败在独立注入盘上复验。 |
| `--workbench-copy-progress` · `xtask-41262-1796554477936945000-0/` | 同一复制操作在工作台帧中从 32768 推进到 188416 / 2097169 字节，目录仍为代次 0。正常关机后独立读回源文件及完整副本。进行中截图显示操作、阶段及字节数。 |

**同候选上的控件缺口。** 在 201 项目录的真实来宾截图中，文件列表使用 Up / Down 按钮，没有可拖动的滑块。为单独核对拖动，宿主在同一只读盘上重放来宾首页轨迹，选中第一行，再把指针沿列表右缘从 (396, 162) 移至 (396, 642)。单纯移动与按住左键拖动后释放的完整画面 SHA-256 相同（`34bb89523763709f98ec1cdd43218589bc0fde710d014eea8bc333a3f24fe92f`）；同起点追加 28 次方向键，列表正文区域有 21200 个像素变化。三条输入轨迹和帧保留在分页运行目录的 `at07-drag-control/`。共享工作台的指针移动处理只更新坐标，复制状态的绘制目前只输出文字。[输入处理](../../kernel/src/workbench/mod.rs) · [工作台绘制](../../kernel/src/workbench/render.rs)

布局、键鼠焦点、跨页与覆盖隔离子项通过。文件列表拖动滚动条和复制的图形进度条仍待实现，AT07 的 M4 完整控件验收保持开放。[绘制与控件](../mvp-plan.md#绘制与控件) · [输入规则](../mvp-plan.md#输入规则)

另通过 6 项定向宿主测试，覆盖非紧密行跨度和颜色字节顺序、越界裁剪、非法 framebuffer、不同尺寸的可见焦点、滚动后保留草稿及模态隔离。6 次 QEMU 启动含回收共 76.487 秒，4 次正常关机，2 次在预期终点由宿主回收。6 个 QEMU 进程、15 个任务容器及 12 个私有套接字目录均已回收。四个运行目录共保留 9 张专用稀疏 raw、16 份 FAT、35 张来宾帧及日志，其中 18 张只读帧与宿主逐像素对照。

### 2.56 T26 AT07 文件列表滚动条

2026-12-06（Asia/Shanghai），从 `ea42319` 加本批文件区改动构建。两组均使用 QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768，单次限时 60 秒。分页用普通 release 内核，SHA-256 为 `d3cacf03bc9a58083191dc41584a86976268b9e75eeda6d3e010f8b6f856b1be`。布局入口使用同一源码的 boot-test 内核，SHA-256 为 `830ec1fdc86d6844188be41e0d06167867a3b1b25a8a4297f9425fb230c7c1a0`。

| 检查 | 观察结果 |
| --- | --- |
| 滑块与释放 | 首页 200 项，每屏 22 行。按住滑块移到中段时首个可见行索引为 89，拖出轨道再松键后为 178；两帧均保留原选中行 0。松键后移回列表，点击第一行选中索引 178，再拖回顶部仍选中该项。中段、底部及顶部的滑块和轨道颜色均经独立像素取样。 |
| 对话框、草稿与键盘 | 新建目录对话框打开后在背景拖动，视口仍在顶部，焦点仍为 `DialogInput`，终端草稿仍为 3 字节。关闭对话框后成功提交 `pwd` 并返回 `/data`。方向键走到第 200 项，Tab、Enter 翻页并打开 `p200.txt`。 |
| 帧与磁盘 | `--workbench-previews` 的 16 张来宾帧与宿主重放逐像素一致。来宾正常关机，mtools 独立读回全部 201 个原始文件，逐字节一致，fsck 返回 0；只读盘前后 SHA-256 均为 `ca72309afde903e0bedda241899552efa49e2e11691294a5eab41f16f6ff021b`。另用 `--workbench-layout` 复验单 / 双面板、键盘焦点、详情和错误文字，六帧一致，整盘摘要一致。 |
| 原缺口对照 | 新宿主使用[上轮](#255-t26-at07-工作台交互与控件缺口)相同的只读盘、启动标识和三条输入轨迹重放。从 (396, 162) 到 (396, 642)，上轮仅移动与按住拖动的整帧相同；本轮文件正文矩形（x 14–386、y 152–679）有 15311 个像素不同，比较区域排除了滚动条。 |

宿主回归覆盖拖动期间输入重置、换页快照、轨道翻一屏、恰好装满一屏时的行点击，以及窄屏一行视口的拖动端点。本次复验通过 `xtask check` 和 `xtask test --host`（184 项通过，1 项 AT06 专项默认跳过）。输入重置在宿主注入；真实来宾验证了正常松键及模态隔离。

分页证据在 `target/xtask-54755-1796555466569763000-0/`，原轨迹对照在其 `at07-drag-control/`。布局证据在 `target/xtask-61502-1796555558051834000-0/`。两次 QEMU 含回收累计 33.336 秒，分页来宾自然退出，布局来宾在预期终点由宿主回收。PID 55850、62343、4 个任务容器及 4 个私有套接字目录均已退出或回收。两个运行目录分别约 187 MiB、118 MiB，保留专用盘、内核、帧、输入和日志。

### 2.57 T26 AT07 复制图形进度条

2026-12-06（Asia/Shanghai），在列表滚动条提交 `d0d8a7f` 上接入共享复制记录。进度条与文字使用相同操作的阶段、已接受字节和源文件总长。当前操作终结时活动条撤下，打开原操作详情时显示其终态。首轮故障截图中卷标题显示 `Offline  WRITABLE`，服务同时拒绝写入。修正离线卷的标题后重新执行两组真实来宾检查。

| 检查 | 最终候选的证据 |
| --- | --- |
| 进行中 | 普通内核下，图形终端操作 3 的两张截图分别显示 32768、114688 / 2097169 字节，1000 像素轨道填充 15、54 像素。串口发起的覆盖操作 5 显示 147456 字节，填充 70 像素。各帧的数字按锁定字体从截图读取，比例与操作记录一致。两次提交后活动条消失，目录代次依次变为 1、2。 |
| 完成与读回 | 图形复制和确认覆盖的原操作详情均显示 `Complete` 和 9001 / 9001 字节，成功条填满 1000 像素。正常关机后独立 FAT 工具逐字节读回文件。大文件用例中源与副本各 2097169 字节，fsck 返回 0；传输用例以只读方式重新打开后整盘摘要一致。 |
| 失败与读回 | 在隔离盘覆盖 `replace.bin`，第一块被 FAT 接受后注入写错误。详情显示 `FAILED at Copy` 和 4096 / 9001 字节，错误色填充 455 像素；原记录的持久化确认值为假。卷标题显示 `Offline  WRITES BLOCKED`。关机请求被拒后宿主回收来宾，独立 mtools 无法读出该目标，fsck 报告目录项大小 20 字节、簇链长度 0 及脏位。两项工具退出码均为 1。 |

两组入口使用 QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768、每次启动限时 60 秒。普通 release 内核 SHA-256 为 `26cb7abe193cef48fecb691dda4c1fd268024b0b3bd3290cdbdd9aefc3589cd2`，故障注入 boot-test 内核为 `10d0eecfb1e852a5d8cbab3c99f5e24b9e0433b8847fd37532bc42750456caaf`。分页滚动与模态隔离的复验另见[第 2.56 节](#256-t26-at07-文件列表滚动条)。

正式进度与传输目录分别为 `target/xtask-82763-1796556657261252000-0/`、`target/xtask-85659-1796556714338362000-0/`；前者的 `verify-copy-captions.py` 与 `copy-captions.json` 保留独立字形读回及像素计数。首轮目录为 `target/xtask-72841-1796556342127565000-0/`、`target/xtask-75514-1796556397436945000-0/`。宿主覆盖最小 320 × 240 布局、未知总长、空文件、全量接受后写回失败及输入错误的显示优先级。`xtask check` 通过，`xtask test --host` 通过 185 项，1 项 AT06 专项默认跳过。

两轮共 8 次无窗口启动，VM 含回收累计 99.401 秒。6 次正常关机，两个注入来宾在预期失败终点由宿主回收。8 个 QEMU 进程、22 个任务容器和 16 个私有套接字目录已回收。每轮保留 17 张来宾帧及专用盘、日志，进度和传输目录每轮分别约 136 MiB、241 MiB。

### 2.58 T26 AT11 容量边界复验

2026-12-11（Asia/Shanghai），从干净的 `dev` 提交 `58305dd` 构建，代码基线为 `8dd2431`。两提交间只有文档变更。本轮按 [AT11 契约](../mvp-plan.md#17-故障验收材料与证据)复验 FR03、FR06、FR07、FR09、FR10。宿主为 macOS 27.0.1 arm64，沿用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB 和锁定的 Debian ARM64 FAT 工具镜像。六个 VM 入口均使用 `--timeout-secs 60`。普通 release 和 boot-test 两种 ELF 的 SHA-256 与 [AT07 最终候选](#257-t26-at07-复制图形进度条)一致。

| 边界与入口 | 本轮观察 | 运行目录 |
| --- | --- | --- |
| 输入 · `--shell-equivalence`、`--workbench-equivalence` | 宿主、COM1 和图形终端均执行了完整的 4096 字节命令。第 4097 字节触发整行拒绝。图形终端按 Enter 清空后仍保留已有结果，下一条命令读回全部 4074 字节。独立 FAT 工具只读回预期文件，DATA 外字节一致。 | `target/xtask-2259-1796991070848279000-0/`、`target/xtask-3456-1796991109003961000-0/` |
| 历史 · `--workbench-history` | 两端各保留最近 100 条，回看原文和顺序一致。第 101 条提交后，串口编辑回执的淘汰数为 1，图形首张满载帧逐字形读得 `history-drop:1`。继续提交和回看旧快照时，实时计数增至 3，旧快照保持原内容。滚动后保留草稿和光标，可补成 `pwd`。每端历史占 101 页，200 项目录页、64 KiB 预览和 400 KiB 历史快照共存时堆峰值为 674216 字节。 | `target/xtask-4748-1796991159964091000-0/` |
| 查询 · 宿主字节边界、`--workbench-queries` | 宿主定向测试 `query_counts_exact_compact_json_bytes_after_projection` 通过，投影后的紧凑 `records` JSON 恰好 1048576 字节成功，1048577 字节报 `ByteLimit`。图形终端的命令 12 返回完整的 1000 行，命令 13 返回 `RowLimit`、`limit=1000`、`observed=1001`，命令 14 的 `pwd` 返回 `/data`。来宾堆峰值为 211360 字节，关机后整盘摘要一致。 | `target/at11-20261211.iM2LsY/query-byte-limit.log`、`target/xtask-9702-1796991261194496000-0/` |
| 操作记录 · `--workbench-recovery` | COM1 在上限处看到操作 1–256。完成第 257 条后，仅操作 1 被淘汰，保留 2–257。已淘汰和未分配的编号分别得到 `OperationEvicted`、`OperationUnavailable`，工作台也显示淘汰提示。首启关机后独立读回 31 个文件，次启只读打开同一 DATA，整盘摘要一致。 | `target/xtask-31443-1796991356434046000-0/` |
| 目录 · `--workbench-previews` | 两页分别有 200 项和 1 项。文件区拖动与键盘跨页后能打开第 201 项。正常关机后独立 FAT 工具逐项核对全部 201 个文件，盘面检查通过，整盘摘要一致。 | `target/xtask-33965-1796991418552920000-0/` |

**证据与资源。** 宿主定向测试和六个 VM 入口均返回 0。8 次启动中，6 次由 QMP 确认 `guest-shutdown` 并自然退出为 0，2 次命令等价用例在到达预期终态后由宿主回收。VM 含回收累计 185.389 秒，8 个 QEMU 进程、17 个工具容器和 15 个私有套接字目录均已核对回收。六个运行目录共保留 13 张稀疏 raw、20 份 FAT、43 张来宾帧和原始日志，目录合计实占约 1.17 GiB（含构建中间产物）。

汇总在 `target/at11-20261211.iM2LsY/`。`candidate.txt` 保留候选、工具和输入摘要，`run-audit.json` 关联每次启动、终态、资源核对和 FAT 夹具摘要，`history-captions.json` 记录按锁定字体从四张 PPM 读取的淘汰提示及帧摘要。AT11 通过本地复验，T26 的后续故障用例继续按[当前状态](../status/current.md#接下来的事项)推进。

### 2.59 T26 存储拒绝与故障复验

2026-12-11（Asia/Shanghai），在干净的 `dev` 提交 `341098b` 上复验 AT12。代码基线为 `8dd2431`，普通 release 与 boot-test 的 ELF SHA-256 均与 [AT11](#258-t26-at11-容量边界复验)一致。沿用 macOS 27.0.1 arm64、nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB 与锁定的 Debian ARM64 FAT 工具镜像。每次 VM 启动限时 60 秒。三组 VM 的命令、串口、图形帧和独立读盘路径均可从各自的 `steps.txt` 追溯。

| AT12 用例 | 来宾与独立盘面结果 |
| --- | --- |
| 同名、源不存在与非法路径 | 可写盘的同名复制返回 `AlreadyExists / Create`，对象为 `/data/keep.bin`。缺失源 `/data/missing.bin` 返回 `NotFound / Read`，记录保留目标 `/data/never.bin`。越卷路径返回 `InvalidPath / Validate`、`Path(OutsideVolume)`，无有效目标对象。同一批次的大小写别名对照返回 `SameFile / CheckTarget`。四条拒绝均记录 0 字节及无已知修改。默认冲突和取消覆盖后，独立 FAT 工具读回 `keep.bin` 的原始 33 字节，目录中没有 `never.bin` 或 `outside.bin`，DATA 外字节一致。 |
| 只读与未挂载 | 同一 DATA 只读重开时，新建副本、覆盖复制和覆盖文本均在 `Validate` 返回 `ReadOnly`，三个对象与请求一致。正常关机前后整盘摘要一致。主备 GPT 均无效或 FAT BPB 无效时，串口和工作台对 `/data` 的列表请求及 `/data/denied.txt` 的写入请求均返回 `Offline / Validate`，同时可查回最初的 `Corrupt / Mount`。两张隔离盘启动前后整盘摘要各自一致。 |
| 显式覆盖失败 | 标为 `Io / Copy` 的原操作保留 `InjectedWrite`、最后完成的 `Truncate`、已接受 4096 字节、目标状态未知和未确认持久化。工作台详情关联同一操作 ID。传输故障盘的 mtools 与 `fsck.fat -n` 均返回 1，目录项声明 20 字节、簇链长 0。写入故障专项的另一张盘可读回 20 字节，内容为新负载的前缀，FAT 仍报错。两例的 DATA 外字节均与原盘一致。 |

同一批运行也覆盖了 AT13–AT15。以下结论来自同候选的写入故障及坏盘回归。

| 验收 | 证据 |
| --- | --- |
| AT13 满卷与部分修改 | 满卷夹具只余一簇。新文件复制返回 `ResourceLimit / Copy`、`Budget`，最后完成 `Create`，已接受 512 字节。独立检查确认该簇已耗尽，簇内 512 字节匹配夹具。显式覆盖保留 `Truncate` 后的首错和 4096 字节进度。两端详情保留目标与持久化状态，目录刷新报告失败。 |
| AT14 写回与电源 | 文件同步注入返回 `Io / FileSync`，最后完成 `Write`，已接受 7 字节，目标和持久化均未知。最终设备 flush 注入返回 `Io / DeviceFlush`，最后完成 `Unmount`，目标为 `present`，持久化仍未知。独立 FAT 工具读回后者的 7 字节 `revised`。两例的正常关机和重启均被 `Offline` 门禁拒绝，串口和工作台可查回同一首错，离线卷仍可查询。 |
| AT15 GPT 与 FAT | 主 GPT CRC 损坏时使用有效备表，保留 `header-crc` 并仅允许读取，正常关机后独立读回种子文件。双表 CRC 损坏保留两个 `HeaderCrc`，非法 FAT 保留 `Fat(Corrupt)`。两张离线盘仍可查询系统状态。三张故障盘的启动前后摘要各自一致。 |

| 入口 | 运行目录 |
| --- | --- |
| `xtask test --host` | `target/xtask-43592-1796991757473663000-0/` |
| `--workbench-transfers` | `target/xtask-44222-1796991771196954000-0/` |
| `--workbench-write-failures` | `target/xtask-46532-1796991841287988000-0/` |
| `--workbench-storage-faults` | `target/xtask-49447-1796991943000072000-0/` |

**证据与资源。** 四个入口均返回 0。宿主通过 185 项，1 项 AT06 专用夹具按既有规则由专项入口运行。10 次无窗口启动中，3 次 QMP 确认正常关机，7 次在预期故障终态后由宿主回收。VM 含回收累计 91.624 秒。已核对 10 个 QEMU 进程、26 个工具容器和 20 个私有套接字目录回收。三个 VM 目录实占约 767 MiB，保留 17 张稀疏 raw、27 份 FAT、37 张来宾帧及日志。

汇总在 `target/at12-20261211.umr4iJ/`。`refusals-and-effects.json` 逐项列出从原始日志核对的对象、阶段和副作用，并关联 FAT 提取结果。`run-audit.json` 记录候选 ELF、启动终态、资源核对与 FAT 夹具摘要。AT12–AT15 通过本地复验，T26 继续推进 AT16。

### 2.60 T26 AT16 块请求超时与 DMA 隔离复验

2026-12-11（Asia/Shanghai），从干净的 `dev` 提交 `27d97ff` 构建，代码基线为 `8dd2431`。按 [AT16 契约](../mvp-plan.md#17-故障验收材料与证据)复验 FR03、FR08、FR09。宿主为 macOS 27.0.1 arm64，使用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768 和固定固件。两次均用 SHA-256 为 `10d0eecfb1e852a5d8cbab3c99f5e24b9e0433b8847fd37532bc42750456caaf` 的 boot-test 内核、同一专用只读 DATA 和不同引导盘。执行 [`--workbench-device-timeout --timeout-secs 60`](standards.md#t23-块请求超时与-dma-隔离) 返回 0。

| 核对对象 | 本轮证据 |
| --- | --- |
| 请求与隔离 | 两次 `sync` 均提交真实 VirtIO flush，测试适配器隐藏 used 完成观察。HPET 均在 2000000000 ns 报请求超时。隔离时各保留两个共享记录和两个队列分配，提前释放和重新分配均被拒。 |
| 确认复位后释放 | 设备复位确认、关闭 PCI bus master 后，共享和队列分配均归零，无数据回拷。请求等待期间 QMP 投递一个 `s`，退出等待后保留该草稿并续输 `ystem`，来宾返回系统表。工作台与 COM1 读到同一笔 `Io / DeviceFlush`，最后完成 `Unmount`，持久化未确认。卷查询返回 `offline` 和原操作 ID，来宾帧的卷标题为 `/data  Offline  WRITES BLOCKED`。后续 `ls` 返回 `Offline`，关机和重启返回 `ShuttingDown`。 |
| 未获得复位确认 | 第二例另隐藏设备复位确认。复位等待在 92414000 ns 耗尽轮询预算，保留原请求的 `BLOCK_TIMEOUT` 及复位的 `BLOCK_POLL_BUDGET`。两个共享记录及两个队列分配仍保留，来宾受控停止。 |
| 独立读盘 | 启动前及两次回收后，DATA 的整盘 SHA-256 均为 `0882e0440e0c3fe208378cfa1447afcd3b0ac072621eb6ae29831c8dfcbc2259`。mtools 独立读回唯一的 `seed.txt`，全部 20 字节匹配夹具，`fsck.fat -n` 返回 0，DATA 外字节一致。 |

**证据与资源。** 运行目录为 `target/xtask-54318-1796992298943925000-0/`。两次启动的 QEMU PID 为 55703 和 56108，分别在预期诊断或受控停止终态后由宿主回收，累计 14.855 秒。2 个 QEMU 进程、5 个工具容器和 4 个私有套接字目录均已核对回收。运行目录实占约 220 MiB，保留 4 张稀疏 raw、7 份 FAT、7 张来宾帧和原始轨迹。

汇总在 `target/at16-20261211.ywMwEi/`。`timeout-trace.json` 从实际串口、QMP 和 PPM 复核两次隔离、首错及卷标题，并记录三次磁盘摘要。只在内存中分别把确认复位后的 bus master 改为 1、未确认终态的队列分配改为 0，两条改写轨迹均被拒。`run-audit.json` 记录候选 ELF、退出原因和资源回收结果。AT16 通过本地复验，T26 继续推进 AT17。

### 2.61 T26 AT17 资源循环与压力复验

2026-12-11（Asia/Shanghai），从干净的 `dev` 提交 `471e2af` 构建，代码基线为 `8dd2431`。复验 AT17 覆盖的 FR03、FR08、FR12。使用 macOS 27.0.1 arm64、nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB 和固定固件。普通 release 及 boot-test 的 ELF SHA-256 均与 [AT12–AT15 复验](#259-t26-存储拒绝与故障复验)一致。执行 [`--workbench-resource-cycles --timeout-secs 60`](standards.md#t25-at17-资源循环与压力验证) 返回 0。

| 核对对象 | 本轮证据 |
| --- | --- |
| 同盘复制、读回与删除 | 同一张可写 DATA 在一次来宾启动内完成 100 轮、300 条文件命令。对照关机后的独立 FAT 读回，100 份副本的 513 字节均一致。200 次自动刷新与复制或删除操作关联，末次查询为操作 502、目录代次 200。关机前保留操作 247–502，全部成功，淘汰 246 条。 |
| 堆与物理帧 | 初始目录帧的堆占用为 63600 字节，第 53–100 轮删除并刷新后的堆占用均为 **78080 字节**，末轮采样记录的历史峰值为 82936 字节。全部 201 个已提交目录采样位置的物理帧占用均为 5058560 字节，待处理标记与活动复制编号均为 0。 |
| 空闲后的块请求 | QMP 对 DATA 的读／写／flush 计数从 178／0／0 增至 **72416／9600／1500**。末次删除后的两次空闲报告维持绘制代次 602，第三次 QMP 取样与循环结束时一致。 |
| 正常关机与独立读盘 | 可写轮由 QMP 确认 `guest-shutdown`，QEMU 自然退出 0。独立 FAT 工具只列出并读回 `source.bin`，513 字节的 SHA-256 为 `967129239107761351e75fc54d050b043d0b89ab606d8e17a0d5f37bff1ef381`。FAT 结构与 DATA 外字节核对通过。 |
| 隔离压力 | 在固定 1 MiB 堆上申请 2 MiB、对齐 4096 字节，来宾报告 `ALLOC_FAILURE / allocation` 后受控停机。64 项事件队列收到 65 项，有序处理 64 项、拒绝 1 项，来宾继续至 READY。另两次只读启动验证 200 项目录页、64 KiB 预览与 400 KiB 图形历史快照共存，堆峰值 674216 字节，两端历史各占 101 页。清屏后仍可续页；两次正常关机、整盘摘要一致，独立 FAT 读回 201 个文件。 |

**证据与资源。** 运行目录为 `target/xtask-62823-1796992745380708000-0/`。五次启动中，三次正常关机，两次压力对照在预期终态后由宿主回收，VM 含回收累计 83.619 秒。已核对回收 5 个 QEMU 进程、8 个工具容器和 6 个私有套接字目录。运行目录实占约 267 MiB，保留 6 张稀疏 raw、10 份 FAT、8 张来宾帧和原始日志。

汇总在 `target/at17-20261211.II7hpQ/`。`cycles-audit.json` 从原始 COM1、来宾帧和 QMP 重新核对副本数据、堆占用稳定区间和块请求计数，独立读盘路径同时留存。将第 90 轮的堆样本在内存中增加 8 字节，复核器拒绝该反例。`run-audit.json` 保留候选 ELF、各次启动结果和回收核对。AT17 通过本地复验，T26 继续推进 AT18。

### 2.62 T26 AT18 空闲与复制期输入响应复验

2026-12-11（Asia/Shanghai），在本地 `dev` 的 `471e2af` 上运行。工作区仅有 AT17 验收文档改动，代码基线为 `8dd2431`。本轮复验 FR03 和 FR12。宿主为 macOS 27.0.1、Darwin 27.0.0 arm64，沿用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB 和 1024 × 768。两次启动共用 boot-test ELF、引导镜像和专用可写 DATA。ELF SHA-256 为 `10d0eecfb1e852a5d8cbab3c99f5e24b9e0433b8847fd37532bc42750456caaf`。[AT18 入口](standards.md#t25-at18-空闲与复制期输入测量)返回 0。

| 负载 | 输入样本 | 最短 / P95 / 最长（ms） | 宿主 1 / 5 / 15 分钟负载（启动前 → 退出后） |
| --- | ---: | --- | --- |
| 空闲，可写盘挂载 | 100 | 13.116 / **13.921** / 15.019 | 5.11 / 5.05 / 4.95 → 8.31 / 5.72 / 5.19 |
| 复制 6291473 字节 | 100 | 13.370 / **27.360** / 30.291 | 7.80 / 5.65 / 5.17 → 7.30 / 5.62 / 5.16 |

从原始串口逐次配对 PS/2 按下码接收与该字符所在 framebuffer 帧写入完成的 HPET 时间，按最近秩重算第 95 个排序样本，两组均低于 150 ms。每轮收到 300 个扫描码字节，丢弃 0，观察到 100 次释放。复制期间的 100 帧均关联同一未完成操作 3，目录代次始终为 0，首末采样帧已接受的字节由 45056 增至 2232320。第 99、100 个输入的画面核对了输入行及 `source.bin`，复制轮同时核对 `Copy #3  Copy`。

两次均收到 QMP `guest-shutdown`，QEMU 自然退出 0。空闲轮前后整盘 SHA-256 相同。复制完成后目录刷新至代次 1，独立 FAT 工具对照合成夹具逐字节核对 `source.bin` 与 `clone.bin`，均为 6291473 字节，SHA-256 均为 `12f870e31cc539b4bd5b345e19ed3474289f28f3df8752fc107a0a547aa5995a`。`fsck.fat -n` 返回 0，DATA 外字节一致。

**证据与资源。** 运行目录为 `target/xtask-71999-1796993093956619000-0/`，含两组原始串口、QMP、样本 JSON 和独立 FAT 取证。两次启动含回收累计 18.489 秒，2 个 QEMU 进程、3 个工具容器和 4 个私有套接字目录均已核对回收。运行目录实占约 172 MiB，保留 2 张稀疏 raw、3 份 FAT 和 6 张来宾帧。独立复算与资源核对分别见 `target/at18-20261211.z87Y40/timing-audit.json`、`run-audit.json`。AT18 通过本地复验，T26 继续推进 AT22。

### 2.63 T26 AT22 目录联动与旧引用复验

2026-12-11（Asia/Shanghai），在干净的 `dev` 提交 `d8eb699` 上复验 AT22 的 FR09、FR10，代码基线为 `8dd2431`。沿用 macOS 27.0.1 arm64、nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768 和固定固件。两次自动演示共用 SHA-256 为 `26cb7abe193cef48fecb691dda4c1fd268024b0b3bd3290cdbdd9aefc3589cd2` 的普通 release ELF，与 [AT11 的 T22 次启](#258-t26-at11-容量边界复验)一致。宿主测试和 [`xtask demo --timeout-secs 60`](standards.md#t18-自动演示与独立读盘) 均返回 0。宿主通过 185 项，AT06 专用夹具沿用专项入口。

| 验收范围 | 本轮结果 |
| --- | --- |
| 目录显式联动 | 从改名回复执行 `Locate`，文件区切到 `archive` 末页并选中第 201 项 `kept.txt`。原终端草稿 `pwd` 提交后仍返回 `/data`，点击 `To terminal` 后才返回 `/data/archive`。随后相对路径 `rm temp.txt` 删除 `/data/archive/temp.txt`。 |
| 旧快照与目标复核 | 旧复制快照保留 `/data/archive/temp.txt` 的原引用。原路径消失时来宾帧显示 `Locate: original path is gone.`，以相同字节重建原路径后，回到旧快照仍显示 `Stale reference. List again and reselect.`。文件区预览与重开后的预览均读回 16 字节 `hello RadishRoot`，文件区与终端详情指向同一原改名记录。 |
| 同盘读回与启动身份 | 两次均由 QMP 确认 `guest-shutdown`，QEMU 自然退出 0。独立 FAT 工具核对两个目录和全部 203 个文件，`temp.txt` 已消失，DATA 外字节一致。次启只读打开同一盘，根目录仍可读，初次启动的写入 ID 返回 `ForeignBoot`，已删目标返回 `NotFound`。终端原游标可正常续页，整盘 SHA-256 前后同为 `7bafc5af9eee85bc44867134ca191ae8b7599366f7d59e57d1f7a7683e9cfa8a`。 |
| 事件缺口与同序号隔离 | 复用 AT11 同代码基线的 `--workbench-recovery` 原始记录。在 33 代变更积压后，工作台用新查询 37 从第一页恢复 31 项，更新来源为 0。旧快照仍为代次 0，详情查回原操作，原草稿仍可提交。重启后旧启动的 `:3` 返回 `ForeignBoot`，当前启动的 `:3` 可查回当前读取记录。独立 FAT 读回 31 个文件，只读重开前后整盘摘要一致。 |

**证据与资源。** 本轮自动演示位于 `target/xtask-80917-1796993463826116000-0/`，宿主测试位于 `target/xtask-80282-1796993451664051000-0/`。两次 VM 含回收累计 27.709 秒，2 个 QEMU 进程、4 个工具容器和 4 个私有套接字目录均已核对回收。演示目录实占约 164 MiB，保留 2 张稀疏 raw、4 份 FAT 和 22 张来宾帧。复用的 AT11 T22 运行目录为 `target/xtask-31443-1796991356434046000-0/`。

本轮汇总在 `target/at22-20261211.toXFB8/`。从两批原始串口和三张 PPM 对照固定字体核对的提示、操作 ID、目录清单和盘面摘要见 `at22-audit.json`。本轮启动与资源核对见 `run-audit.json`。AT22 通过本地复验，T26 继续推进 AT24。

### 2.64 T26 AT24 系统状态与操作详情复验

2026-12-11（Asia/Shanghai），在干净的 `dev` 提交 `29beea6` 上复验 AT24 的 FR08、FR09，代码基线为 `8dd2431`。两次启动共用普通 release 内核，ELF SHA-256 为 `26cb7abe193cef48fecb691dda4c1fd268024b0b3bd3290cdbdd9aefc3589cd2`。宿主为 macOS 27.0.1 arm64，沿用 nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768 和固定固件。宿主测试及[`--workbench-status --timeout-secs 60`](standards.md#t20-系统状态查询与-at24)均返回 0。宿主通过 185 项，AT06 专用夹具沿用其专项入口。

| 验收对象 | 本轮证据 |
| --- | --- |
| 系统与内存口径 | `system` 和 `inspect system` 在 COM1 和工作台返回相同版本及当次启动身份。由引导内存图独立重算，健康盘和离线盘的可用帧总量分别为 467148800 和 471883776 字节，纳管量分别为 466493440 和 471228416 字节。两场景绘制阶段均分配 5058560 字节物理帧，另列未纳管的 655360 字节及整机状态未知。两端堆查询使用 1048576 字节分母，实际占用按各自查询时点记录，健康盘与离线盘的来宾帧堆峰值分别为 69520 和 67672 字节。 |
| 健康只读 DATA | 磁盘容量 1073741824 字节、DATA 卷容量 938458624 字节。两端均报告只读且支持 flush，卷状态为 `ready`。两端查回同一笔成功列表操作 `:3` 和写入拒绝 `:4`，后者为 `ReadOnly / Validate`，对象为 `/data/denied.txt`，无已知修改。QMP 确认正常关机后，独立 FAT 工具仅读回 `seed.txt` 的 18 字节，盘面检查通过。 |
| 可写设备上的离线 DATA | 独立检查确认主、备 BPB 的扇区大小字段已在专用副本上清零。磁盘仍报告可写，卷显示 `offline` 并关联首次挂载操作 `:1` 的 `Corrupt / Mount` 与 `Fat(Corrupt)`。工作台从卷对象打开的 Details 与两端的 `inspect operation` 均返回原记录。后续 `ls` 在新操作 `:3` 返回 `Offline`，`pwd` 仍返回 `/data`。宿主在诊断终态回收来宾。 |
| 交互与磁盘 | 两场景共 10 张来宾帧通过检查，健康盘的 4 张适用帧通过宿主逐像素重放。健康盘和故障盘的运行前后整盘摘要各自一致，DATA 外字节均与源盘一致。 |

**证据与资源。** 宿主测试位于 `target/xtask-95282-1796993803195990000-0/`，VM 运行位于 `target/xtask-97270-1796993820228963000-0/`。两次 VM 含回收累计 31.725 秒，其中一次正常关机，一次在预期诊断终点由宿主回收。2 个 QEMU 进程、3 个工具容器和 4 个私有套接字目录均已核对回收。VM 目录实占约 144 MiB，保留 3 张稀疏 raw、3 份 FAT、10 张来宾帧和原始日志。汇总 `target/at24-20261211.Oyawtx/` 下的 `status-audit.json` 保留独立复算、两盘 BPB 对照及原操作，`run-audit.json` 保留候选摘要与资源核对。

**T26 本地收口。** 按任务契约逐项核对以下实际运行证据。

| 必需范围 | 复验依据 |
| --- | --- |
| AT04、AT07 | [AT04 运行时与非法输入](#254-t26-at04-运行时故障与非法输入复验)基于 `ebaff37`。随后在代码基线 `8dd2431` 上重放 [AT11 的串口与图形输入](#258-t26-at11-容量边界复验)和 [AT17 的分配失败、队列溢出](#261-t26-at17-资源循环与压力复验)。AT07 的[布局与模态](#255-t26-at07-工作台交互与控件缺口)、[拖动滚动条](#256-t26-at07-文件列表滚动条)及[复制进度和终态](#257-t26-at07-复制图形进度条)按各轮候选验证。最新代码基线的 [AT11 分页](#258-t26-at11-容量边界复验)和 [AT12 覆盖确认](#259-t26-存储拒绝与故障复验)补证相关交互。 |
| AT11–AT18 | 在 `8dd2431` 上复验[容量边界](#258-t26-at11-容量边界复验)、[存储拒绝与故障](#259-t26-存储拒绝与故障复验)、[超时和 DMA](#260-t26-at16-块请求超时与-dma-隔离复验)、[资源压力](#261-t26-at17-资源循环与压力复验)及[输入响应](#262-t26-at18-空闲与复制期输入响应复验)。 |
| AT22、AT24 | 同一代码基线的[目录联动、旧引用与事件缺口](#263-t26-at22-目录联动与旧引用复验)及本节的状态与原操作详情均通过。 |

先前发现的滚动条、复制进度和离线标题问题已有实际修复与复测证据。在 T26 的已实现范围内未发现未解决的 P0／P1。T26 本地验收通过，下一项为 T27 开发镜像候选与范围收口。

### 2.65 T27 开发镜像候选与覆盖审查

2026-12-11（Asia/Shanghai），用干净的本地克隆重放源提交 `29beea6412cca4d306bc2f68befb0fea3d14116a`。代码基线为 `8dd2431`，两提交之间只有文档变更。源码运行前后均干净。使用 macOS 27.0.1 arm64、nightly-2026-10-13、Limine 12.9.4、QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768，以及清单锁定的 EDK II 固件和本地 Debian ARM64 工具镜像。复用既有缓存和引导材料，构建使用锁定、离线命令。

**构建和重放。** `xtask check`、`xtask test --host`、`xtask build --profile release --fresh` 和 `xtask demo --timeout-secs 60` 均返回 0。常规宿主测试通过 185 项，另有 1 项定向用例由 AT06 的专项入口覆盖。普通 release ELF 的 SHA-256 为 `26cb7abe193cef48fecb691dda4c1fd268024b0b3bd3290cdbdd9aefc3589cd2`，故障注入 ELF 为 `10d0eecfb1e852a5d8cbab3c99f5e24b9e0433b8847fd37532bc42750456caaf`。两次演示均由来宾正常关机，扩展主路径独立核对 203 个文件和两个目录，第二次只读重开同一 DATA。AT23 反例仅把独立 FAT 校验夹具中 `hello.bin` 的首字节改错，复用原工具命令和只读盘，工具指出首字节差异并返回 1。实际读回内容与原期望一致，DATA 整盘摘要保持原值。

开发候选冻结于 `target/t27-20261211.k2x16f/candidate/disk.raw`，逻辑容量为 1 GiB，SHA-256 为 `2e571ec10923c4d965b8d8e2a05dc60d317c127ed1671aff12faad3f386504c1`。这是关机循环实际使用的只读启动盘的同字节副本。独立读回的 ELF 与干净链接产物一致。启动盘中的 ELF、EFI 与配置也和演示盘的读回件逐项一致，两张 raw 分别保存各自的整盘摘要。对启动盘执行只读 GPT 检查、ESP 许可读回及空 DATA 检查，核对全部 44 份来源材料。GPT 校验通过，`sgdisk` 提示 DATA 末尾未按 2048 扇区对齐，采用本阶段锁定的 LBA 2097118。可在候选目录用 `shasum -a 256 -c SHA256SUMS` 核对四项产物，根目录的 `candidate-source.txt`、`candidate-manifest.json` 和 `image-readback/gpt.log` 记录环境、来源和分区核对结果。

`--power-cycles` 连续 20 次用同一只读引导盘、专用可写 DATA 和每轮全新 UEFI 变量运行。20 次串口均报告内存图和 1024 × 768 framebuffer，QMP 均记录正常关机。逐轮读回前一标识、写入新标识、独立 FAT 校验及 DATA 外字节检查均通过。第 21 次只中断隔离副本，来宾已接受 32768 字节，断后目标读回 0 字节，FAT 检出脏位，正常盘摘要保持原值。

**需求覆盖。** 使用 MVP 正式索引从 FR01–FR12 逐项追到 AT01–AT24。`coverage.json` 保存本轮核对所用的关系及证据引用。下表标出本轮重放、已验证的既有结果和 M5 验收项。[正式需求覆盖索引](../mvp-plan.md#需求覆盖索引)

| 验收项 | 候选证据 |
| --- | --- |
| AT01 | 本节的 20 轮正常关机记录使用同一只读引导盘和每轮独立的 UEFI 变量。早期的协议、必要响应、framebuffer 和 panic 注入沿用 [M0 独立故障复验](#216-m0-干净候选补验与本地收口)。已核对两代之间的相应校验分支。 |
| AT02、AT03 | `--fat-only` 和 `--storage-only` 各通过 7 个用例，涵盖跨扇区、UTF-8、只读、GPT、超时和 flush。正常关机的同盘持久化另由本轮循环证实，DMA 复位与缓冲区所有权见 [AT16 独立复验](#260-t26-at16-块请求超时与-dma-隔离复验)。 |
| AT04 | [T26 运行时故障](#254-t26-at04-运行时故障与非法输入复验)包含实际页错误和独立 ELF 定位。此后在同代码基线重放了 [非法输入](#258-t26-at11-容量边界复验)及 [分配失败与队列溢出](#261-t26-at17-资源循环与压力复验)。 |
| AT05、AT06 | 本轮 `demo` 重放扩展主路径，核对帧、操作 ID 和独立 FAT。命令等价、超限恢复及两端完整行历史沿用 [同代码基线的 AT11 实测](#258-t26-at11-容量边界复验)。 |
| AT07、AT08 | 本轮布局与目录工作流入口通过布局、焦点、错误文字、目录操作和只读重开。核对既有的 [滚动条](#256-t26-at07-文件列表滚动条)、[复制进度](#257-t26-at07-复制图形进度条)、[文件操作](#237-t15-复制重命名与覆盖实际验收)及 [覆盖确认和取消](#259-t26-存储拒绝与故障复验)。 |
| AT09、AT10 | [查询契约](#241-t19-查询管道实际验收)和 [预览契约](#238-t16-预览与分页实际验收)分别验证类型与预检、预览边界与原始名称。[同代码基线的回放](#258-t26-at11-容量边界复验)核对查询错误后的输入恢复、二进制与截断帧、目录分页及 201 个文件的独立读回。 |
| AT11–AT18 | 沿用 [T26 本地收口矩阵](#264-t26-at24-系统状态与操作详情复验)中的同代码基线实测。本轮 FAT 与存储回放补证底层失败路径。 |
| AT19、AT20 | M5 验收独立安装和重新启动、目标拒绝、安装中断及在新空白盘重做。 |
| AT21、AT22 | 本轮关机循环重放同盘持久化并另测隔离中断。扩展演示重放跨页定位及旧引用拒绝，沿用 [T26 的事件缺口和跨启动同序号对照](#263-t26-at22-目录联动与旧引用复验)。 |
| AT23、AT24 | AT23 的开发候选证据见本节。M5 验收实际安装入口、完整候选重放及交付许可。AT24 沿用 [健康只读卷与离线卷的同代码实测](#264-t26-at24-系统状态与操作详情复验)。 |

本轮 40 次无窗口启动累计 156.906 秒。24 次正常关机，15 次在预期诊断或交互终点由宿主回收，1 次为隔离中断。轮次审计、原始轨迹与负例位于 `target/t27-20261211.k2x16f/`，40 个来宾进程、63 个工具容器及 52 个私有套接字目录均已核对回收。临时克隆及其中的完整盘、日志与来宾帧保存在 `/private/tmp/radishroot-t27-20261211.gVO1Ga/`，实占约 2.4 GiB。

T27 达到本地验收门槛，M4 本地收口。FR01 的安装部署及 FR12 的完整安装重放和最终交付材料留给 M5。候选用于固定 QEMU 环境下的内部开发与评估。本轮沿用既有 Cocoa 和按键交互证据，实际重放限无窗口模式。未运行真机、其他宿主或远端 CI，镜像重建以行为和读回为验收依据，镜像文件使用各次实际生成的摘要。安装、突然断电时的事务一致性和对外分发分别受[当前 MVP 范围](../mvp-plan.md#16-验收矩阵与需求追踪)及[许可条款](../governance/licensing-and-sources.md)约束。

### 2.66 T28 发行镜像与单盘启动验收

2026-12-15（Asia/Shanghai），在 `dev` 的 PR #4 合并基线 `a6bc2fa685fb4f0ba3e429fc8ec6b4d23a91c5ed` 和本地 T28 差异上执行[打包与启动入口](standards.md#t28-发行打包与单盘启动)。两份定稿产物均标记 `source.dirty=true`，工程版本为 `26.10.0-dev`。两轮共用 199 份相同的源码文件，`sources.sha256` 自身的 SHA-256 为 `6763a933fbbb40a1214cfa0e833d2e812ef99ea25324058190fcc5e63de4ffd2`。宿主 macOS 27.0.1 arm64，nightly-2026-10-13，Limine 12.9.4，沿用[锁定的工具镜像和固件](../../tools/boot/manifest.tsv)。本轮未下载材料，未修改依赖或 T27 冻结候选。

**两次定稿打包。** 表内目录相对仓库根。每轮只使用自身的产物和校验清单。普通 release ELF 摘要均为 `26cb7abe193cef48fecb691dda4c1fd268024b0b3bd3290cdbdd9aefc3589cd2`。

| 入口及产物 | `system.img` SHA-256 | 启动范围 |
| --- | --- | --- |
| `package` · `target/xtask-30521-1797334643284952000-0/package/` | `5b0357fd8a869e44c1a76123257d072e4922fe5ade687ac84597328950b9e2d9` | 仅打包，`not_run` |
| `package --test-boot --timeout-secs 60` · `target/xtask-32101-1797334664532121000-0/package/` | `0cf695d2ec803c1e0d60dc71103af05825e68df47db4edf2ee9674c891cbb275` | 单盘进入工作台并正常关机，`passed` |

**独立验证。** 证据目录为 `target/t28-20261215.8Evw6p/`。其中 `audit.py` 使用 Python 3.14.5 的 hashlib、struct、uuid 和 zlib，从两份成盘独立读取头、数组及分区，核对清单、当前源码和启动证据，结果见 `audit.txt`。两盘均为 2097152 个 512 字节扇区，主备头在 LBA 1 和 2097151，两表 CRC 与内容一致。ESP 为 2048–264191，DATA 为 264192–2097118。两次独立 FAT 检查均确认 DATA 无文件、结构检查返回 0。对启动版另以只读容器运行 `sgdisk --verify` 和 `--print`，未发现分区错误，仍提示 DATA 末尾未按 2048 扇区对齐，与 [T27](#265-t27-开发镜像候选与覆盖审查) 一致。未改变规格。另从成盘 ESP 提取的内核、EFI 和配置与 T27 各自逐字节一致，44 份许可材料与本地锁定来源逐件相符，见 `readback/` 和 `readback.log`。两次新制盘的摘要不同，各自读回通过，不承诺位级复现。

**真实 QEMU。** 定稿启动使用 QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU / 512 MiB、1024 × 768。模板与本次新 VARS 启动前摘要均为 `5d2ac383371b408398accee7ec27c8c09ea5b74a0de0ceea6513388b15be5d1e`。唯一 VirtIO 系统盘为本轮只读 `package.partial/system.img`，关机后重新校验再将目录改名。来宾报告 GPT 未降级。按键前列表完成、条目为 0。通过图形终端执行 `sync` 和 `shutdown`，同步已确认，设备复位及停止记录在电源请求之前，QMP 报告 `guest-shutdown`，进程 32930 自然退出码 0，耗时 3758 ms。初始、同步及电源回复三帧通过独立像素检查和破坏像素反例。本轮未做全帧宿主重放或人工 GUI 验收。详见该轮的 `steps.txt`、`boot-32101-1797334679256022000-4/` 中的 `serial.log`、`qmp.jsonl`、`workbench-screen-report.json` 及原帧。

**隔离与拒绝。** 用原 `image` 入口生成本轮专用开发盘 `target/xtask-16128-1797334084161103000-0/image-16128-1797334091690151000-2/output/disk.raw`。向空 DATA 写入合成 `marker.txt` 并独立读回，整盘 SHA-256 为 `fc5a953f173b1cf256d2759b57d005b57f3a425bec365a3d28ea2542e7a33e3d`。首轮与定稿共四次打包后摘要均不变，最终只读提取的标记也逐字节匹配。仅改副本 `negative.sha256` 中预期镜像摘要的一位，`shasum` 返回 1，准确指出 `system.img` 失败，两个清单仍通过。非法输出参数返回 2。1 秒编译时限的首轮沙盒不允许终止进程组，返回 1（`reap`）。同一检查在宿主机停止并回收进程组后返回 124，两次均未生成有效包，已查无残留进程。日志为 `invalid.log`、`timeout.log` 和 `timeout-host.log`。

**自动检查与资源。** `xtask check` 通过，宿主常规测试 191 项通过（xtask 47、kernel 144），另由 `test --host --shell-equivalence` 跑通 AT06 定向用例。新增 6 项打包测试覆盖不完整目录、摘要损坏、目标冲突、引导材料缺失或改变、错容量、主备表损坏及重算 CRC 后的错位边界。首轮后完善了启动前目录检查、VARS 副本校验、启动目标清单和离线读盘日志，再以上表两轮复验。两次无窗口 QEMU 合计 7550 ms，均正常关机。11 个工具容器与 4 个私有套接字目录已回收。10 个 xtask 运行目录与专项证据合计实占约 1.30 GiB，路径见 `resources.json`。定稿两次打包各子进程用时合计分别为 18.946 秒和 20.515 秒，不代表开发工时。

[T28](../mvp-plan.md#t28-完整发行镜像与校验清单) 达到本地通过条件。AT19、AT23 仅有本项对应的打包与启动证据。未运行 Linux Live 安装、移除介质后启动、安装中断、最终候选全套验证、远端 CI 或对外发布。

### 2.67 T29 Linux Live 安装与目标保护

2026-12-15（Asia/Shanghai），本地 `dev` 提交 `bbe00a2` 加本轮 T29 差异。源包固定为 [§2.66](#266-t28-发行镜像与单盘启动验收) 启动版 `target/xtask-32101-1797334664532121000-0/package/`，`system.img` 的独立预期 SHA-256 为 `0cf695d2ec803c1e0d60dc71103af05825e68df47db4edf2ee9674c891cbb275`。保留原包的 `a6bc2fa`、`dirty=true` 以及启动验收身份，不将后续提交冒充制盘基线。[验收入口与返回值](standards.md#t29-离线安装与目标保护)

**介质。** 授权后下载 [Alpine Linux 3.25.0 virt x86_64](../governance/licensing-and-sources.md#t29-linux-live-来源与许可) 到 `work/t29-live/`，71,303,168 字节，SHA-256 为 `185c413aa9120a3a44caa6a63f8591fd4780f20a551fd3f9a7c96851f3c83360`，与官方散列一致。未做 OpenPGP 验签。macOS 自带 bsdtar 3.5.3 提取内核和 initramfs，分别核对[锁定值](../../tools/boot/manifest.tsv)。QEMU 11.1.2、pc-q35-11.1、TCG、qemu64、1 vCPU、512 MiB，每次复制全新 UEFI 变量。安装时从内存加载 Linux 7.3.7-1-virt 与部署脚本，禁用网络，无宿主挂载、宿主软件安装或新增 Cargo 依赖。

**三次真实 QEMU。** 下列路径相对仓库根。前两轮执行相同的 `verify-install --package` 与 `--sha256` 参数，单次上限 600 秒。第三轮使用第二轮相同的内核、`live.initrd` 和同摘要的源副本，独立重排盘序。

| 运行、来宾 PID 与用时 | 结果及留存位置 |
| --- | --- |
| 首轮 · 53660 · 82.782 秒 | `target/xtask-53258-1797335677898518000-0/`。写入、刷新和来宾读回完成，UEFI 控制字符与首条协议记录同一行，宿主拒绝，退出 1。事后源、目标和原包摘要一致。原盘保留。部署端补行界并增加设备和摘要诊断，宿主保持严格顺序检查，另核对关机记录。 |
| 定稿 · 57404 · 85.590 秒 | `target/xtask-56617-1797335856059243000-0/`。全新目标 `target.raw` 通过来宾和宿主验收，退出 0。见 `steps.txt`、`install.log`、`rr-plan` 和 `input/`。 |
| 非空目标 · 61645 · 51.953 秒 | `target/t29-20261215.soldME/reversed-nonempty/`。将目标排在源前，目标盘最后一个字节为 `0x58`，其余全零。来宾报告 `FAIL stage=blank writes=none code=1`，未出现写入记录。QEMU 正常退出 0，源和目标均未改变。 |

**定稿读回。** `RR-T29-SOURCE` 为只读 `vda`，`RR-T29-TARGET` 为可写 `vdb`，均为 1,073,741,824 字节。启动补充归档内的部署脚本 SHA-256 为 `0b849bed22cdc3605ad585cbf008372ce42bf03e2bddd7d9698c69fc0d9b28c8`。来宾逐盘校验源和全零目标，写入 1024 个 1 MiB 块，完成 fsync 与块设备刷新，读回目标摘要与源相同并关机。宿主复核文件身份、整盘摘要、逐字节比较和主备 GPT。另以 `cmp` 比对原包与安装盘，Python hashlib、struct、zlib 独立核对原包、副本、目标、主备表 CRC、ESP 2048–264191 及 DATA 264192–2097118。专项目录 `target/t29-20261215.soldME/` 保留 `audit.py` 和 `audit.txt`。原有 DATA 末端对齐提示的盘面未变。

**写前拒绝。** 反转盘序时正确识别源 `vdb` 与目标 `vda`。非空目标前后摘要均为 `abfa50fc181ab28daeddd956101e75dbbec928e75ee16771ec2de56ab5e3c69b`。见 `guard.py`、`guard.txt` 和 `reversed-nonempty/run.json`。另将预期摘要首位改为 1，宿主退出 1，未创建目标。指定外部 `--target` 参数退出 2。见 `bad-hash.log`、`bad-target.log`。错误预期摘要用例未改变源盘字节，损坏镜像用例归 T30。

**检查与资源。** `xtask check`、197 项常规宿主测试（xtask 53、kernel 144）及单独的 AT06 通过。新增 6 项覆盖参数、目标独占、别名与容量、包路径、清单和串口证据。3 次来宾共 220.325 秒，均已退出。缓存、运行目录和证据实占约 2.98 GiB，路径见专项目录的 `resources.json`。未运行移除介质后的独立启动、写入中断、完整 AT19 / AT20、远端 CI 或发布。

### 2.68 T30 安装失败与独立启动验收

2026-12-15（Asia/Shanghai），`dev` 的 T29 提交 `cada344` 加本轮 xtask 差异。沿用 [§2.67](#267-t29-linux-live-安装与目标保护) 的 Alpine 3.25.0、QEMU 11.1.2、固件、机器配置和 T28 启动版。镜像构建身份仍为 `a6bc2fa` 加当时差异。预期整盘 SHA-256 为 `0cf695d2ec803c1e0d60dc71103af05825e68df47db4edf2ee9674c891cbb275`。未重制原包，未修改部署脚本和内核。[运行入口与成功条件](standards.md#t30-安装失败与独立启动验收)

**运行索引。** 下列目录均在仓库 `target/` 下。安装侧留存 `steps.txt`、`install.log` 和专用盘。工作台侧每次启动各有串口、QMP、原帧、`workbench-screen-report.json` 和独立变量副本。FAT 工具输出位于对应运行的 `fat-tools-*/output/`。

| 项目 | 运行目录 | 结果 |
| --- | --- | --- |
| AT19 首轮 | `xtask-72037-1797336535983809000-0` | 第三次启动跨页定位超时，保留现场 |
| AT19 原安装盘 | `xtask-85324-1797336733797346000-0` | 从 T29 的 `xtask-56617-1797335856059243000-0/target.raw` 复制，四次启动通过 |
| AT20 误选源盘 | `xtask-21298-1797337570881727000-0` | 同一源副本以两个只读设备接入，`identity` 拒绝。核对同一文件的前后摘要 |
| AT20 非空 | `xtask-96228-1797336823047217000-0` | 仅末字节为 1，`blank` 拒绝 |
| AT20 容量错误 | `xtask-97740-1797336889856075000-0` | 1,073,741,312 字节，`identity` 拒绝 |
| AT20 坏源 | `xtask-98746-1797336904892703000-0` | 翻转源副本最后一位，实际摘要以 `8ccf3812` 开头，`source` 拒绝 |
| AT20 写入中断 | `xtask-1458-1797336957527103000-0` | 只终止一次安装进程，保留 `target.raw` 及 `progress/qmp.jsonl` |
| AT20 新盘重装 | `xtask-3333-1797337026218441000-0` | 全零新盘写入、刷新、来宾读回和宿主整盘校验通过，用时 82.196 秒 |
| AT19 重装复验 | `xtask-5533-1797337136312712000-0` | 仅从上一行的新盘复制，四次启动通过 |

**首次失败与修正。** 宿主在鼠标释放后沿用了 3 秒输入等待。超时时第 6 次目录查询已有 170 条完整记录（`p000.txt` 到 `p169.txt`）及一条未完成记录。现在[定位等待](../../xtask/src/vm_workbench/demo/workflow.rs)仅在尚有请求且收到新的完整目录项时重新计 3 秒空闲时限。半行、重复读取旧数据均不续期。仍要求正确焦点、待处理数归零、目标内容和画面一致，单次无窗口启动总上限保持 60 秒。

**AT19 两组独立启动。** 每组使用三份安装盘副本。四次启动各挂一张 VirtIO 盘，使用不同启动 ID、全新 UEFI 变量，不接入安装源、Linux 内核、初始内存盘或开发引导盘。通过真实 QEMU 的键鼠输入、串口和画面核对。每组依次有 3、13、9、4 帧通过独立像素比对和损坏像素反例，前三次均有 `guest-shutdown`。

- 原样副本只读进入空工作台，完成同步与关机。正常工作副本仅在 DATA 加入固定夹具。文件管理器创建 `work`，终端写入 `hello.txt`、验证冲突保护、复制与重命名。核对预览、两端共享操作详情、失效引用和跨页定位。正常关机后独立读得 `hello.txt` 与 `archive/kept.txt` 均为 16 字节的 `hello RadishRoot`，夹具准备后和操作后 `fsck.fat -n` 均返回 0。同盘只读重启后内容和盘面保持不变。
- 另一份副本的 DATA 内用[既有夹具](../../tools/boot/check-fat.sh)建立 36 MiB FAT32 卷，只留一簇。复制首错为 `Copy / ResourceLimit / Budget`，上个完成阶段为 `Create`，已接受 512 字节，目标持久化状态未知。关机和重启受到保护，宿主按测试约定回收来宾。独立读盘确认空闲簇由 1 变为 0，盘偏移 173014528 的 512 字节与输入前缀一致，`failed.txt` 长度为 0，`fsck.fat -n` 返回 1。仅该隔离故障卷预期出现此结果。未将夹具已知的空间耗尽推断为来宾已诊断出的底层原因。

**AT20 拒绝与中断。** 误选源盘首轮 `xtask-94691-1797336808456890000-0` 的设备参数和拒绝阶段正确，但摘要行列出了未接入的空白观察盘。移除该观察盘后单独复验，表中定稿记录的 `disk` 和前后摘要均指向实际接入的 `input/system.img`。四项写前拒绝均产生 `writes=none`，未进入写入，源与目标前后摘要不变。Linux 从内存启动。另尝试将 ISO、`live.initrd`、`system.img` 指定为 `--target`，均返回 2，未启动来宾。

串口进入 `WRITE` 后，QMP 采到目标写计数 2,080,768 字节，随后终止并回收 PID 2049。该瞬时计数无法证明已持久化字节数。中断盘首 MiB 非全零且与源相同，末扇区全零，缺少刷新和读回记录。摘要 `c079a906e13491a74d5bd835e8877ff3bfd99ec6b7459c5fdf70cc8f1da9547f` 在排他创建被拒和新盘重装后保持不变。中断盘传给 `--installed` 返回 1，因缺少有效安装记录而拒绝启动。五个负例均只记 `installed=false`。另建新盘后，`cmp` 核对与 T28 镜像逐字节一致，独立复算摘要和主备 GPT 头、分区表 CRC 通过。

**检查与留存。** `xtask check`、204 项常规宿主测试（xtask 60、kernel 144）及单独的 AT06 通过。专项目录 `target/t30-20261215.qjTAPS/` 保留命令日志、`baseline.sha256`、`audit.py`、`audit.txt`、`resources.json`。原始 T28 镜像、T29 安装盘、ISO 和 T29 初始内存盘摘要复核一致。含定位超时和误选源盘复验共 18 次无窗口启动，累计 353.408 秒。QEMU、13 个离线工具容器与私有套接字均已回收。该批运行目录与证据约 3.14 GiB。未做 Cocoa 人工体验、安装后 AT21 连续 20 轮、最终候选 AT01–AT24 复验、远端 CI 或发布。

### 2.69 T31 内部交付材料与复验报告

2026-12-15（Asia/Shanghai），本机 macOS arm64，在提交 T30 后、修改交接文档与脚本前执行一次 `xtask package --test-boot --timeout-secs 60`。检出为 `ac43593d4f3743a6996c9deccde318c593669dd3`，工作树干净，工程版本 `26.10.0-dev`。同一轮包为 `target/xtask-29587-1797337894553125000-0/package/`。后续交接核对使用本轮 T31 文档和脚本，原包的 206 份构建输入无变化。[复现与操作](delivery.md) · [来源和许可范围](../governance/licensing-and-sources.md#t31-内部交付材料核对)

| 文件 | 此次可信打包现场记录的 SHA-256 |
| --- | --- |
| `SHA256SUMS` | `10f752ead3cc9e7da7f2922cda23abf15a4e2a8b02fcc0e45af6dafd7da121a1` |
| `system.img` | `f6ec514038abb4838de956faecafdce91498855c3e47331f0be606ec8ab3c7d5` |
| `manifest.json` | `375dc9a679dd530793aad977c6cff7f9af5c6bb3ea78a7ffcbc1157c455b52ce` |
| `sources.sha256` | `fa55de650c67d9b11f2a799b182674029bee64578586152b6a05e01262f50f9f` |

**打包与启动。** 复用 [§2.66](#266-t28-发行镜像与单盘启动验收) 的工具、单盘与空目录判据。QEMU 11.1.2，PC Q35、TCG、1 核 512 MiB。新 VARS、只读单盘、同步和关机通过，PID 31180 自然退出 0，用时 3.915 秒。`boot-29587-1797337912244815000-4/` 留存串口、QMP 的 `guest-shutdown`、三帧独立像素核对与损坏像素反例。DATA 为空，`fsck.fat -n` 返回 0。制盘日志仍有内核分区表刷新提示及 DATA 末尾未按 2048 扇区对齐的提示。独立核对成盘、包内整盘摘要、主备 GPT 头和分区数组 CRC、ESP 和 DATA 边界通过。未挂载宿主磁盘。

**独立来源核对。** 专项目录 `target/t31-20261215.7RNMEu/` 的 `audit.py` 和 `audit.txt` 记录核对方式与结果。逐份比对 SHA-256、Git blob 和清单，206 份输入与该提交一致。核对缓存中 76 个 registry 归档摘要与 fatfs 的锁定 Git 提交。ESP 内核摘要 `26cb7abe193cef48fecb691dda4c1fd268024b0b3bd3290cdbdd9aefc3589cd2`，EFI、配置与 44 份声明读回通过。核对本机固件文件与模板摘要，保留完整 `edk2-licenses.txt`，其摘要为 `1ddeaed2e7d2e9ecb960bdfc1b8ee45387aff70d056d985d145949af3951657c`。

**安装材料仅作离线清点。** 复核原始 ISO、[§2.68](#268-t30-安装失败与独立启动验收) 重装目录的 Alpine 内核与原始 initramfs 摘要，`rr-init` 与当前部署脚本字节相同。按 bsdtar 和独立 newc 解析交叉核对 312 个成员，路径、归档载荷长度、摘要与 ELF `.modinfo` 分别保存在 `initramfs-files.txt`、`initramfs-files.tsv`。含 24 个名称带 `.so` 的库或链接条目、161 个模块。模块自报 GPL 92 个、Dual BSD/GPL 52 个、GPL v2 12 个、GPL and additional rights 3 个、同时含 GPL 和附加权利声明 1 个、Dual MIT/GPL 1 个。此处按成员统计，未推断所有模块都已载入或可对外分发。

**材料与反例。** Python 3.14.5 运行[报告生成器](../../scripts/prepare-acceptance.py)，定稿输出在 `target/acceptance-4t3ojobq/`。`third-party.tsv` 含 44 条 ESP 和 38 条宿主声明，摘要 `12c039aca8f2c9f748545243ed6f33f7622c5fd0d6a6dc809e946233c339e560`。`acceptance-report.md` 从本轮 MVP 规划提取 24 项验收及其需求关系，实测、证据与结论栏均留空。改变清单摘要首位返回 1，非法摘要格式返回 2。用 T28 原包及其正确的清单摘要交接，因构建身份不符返回 1。反例均未产生有效报告，见 `bad-digest.log`、`bad-args.log`、`old-package.log`。六项合成测试另覆盖文件替换、清单越界路径、链接、重复输入、混用记录、许可损坏、缺少补充声明与矩阵缺项。

**边界与回收。** 一次 QEMU 和两个离线工具容器均已退出，私有套接字已回收。打包目录与本轮小型材料约 104 MiB 实占，逻辑镜像 1 GiB。旧包和安装盘保留。此包未执行安装、安装盘启动、人工 GUI、安装后 AT21 或最终全量复验。T30 使用另一份镜像，其安装结果不能移植到本包。未下载、推送、发布或运行远端 CI。

### 2.70 T32 安装后 AT21 入口预验

2026-12-15（Asia/Shanghai），T31 本地提交 `627bfa7` 与本轮 xtask 差异。使用 [§2.68](#268-t30-安装失败与独立启动验收) 的 T30 重装原盘 `target/xtask-3333-1797337026218441000-0/target.raw`，只读核对安装成功记录、字节和 GPT。原盘前后 SHA-256 均为 `0cf695d2ec803c1e0d60dc71103af05825e68df47db4edf2ee9674c891cbb275`。此轮确认[新入口](standards.md#t32-安装后-at21-同盘关机与隔离中断)可执行，最终候选须用自己的安装盘重验。

**正常盘。** `target/xtask-55379-1797339099984400000-0/` 的 `data-55379-1797339102256436000-1/disk.raw` 连续启动 20 次。每次 QEMU 11.1.2、pc-q35-11.1、TCG、1 核 512 MiB、全新 VARS，只接入这张可写副本。逐轮核对 `cycle.txt` 读到上次标记，覆盖为本次启动 ID，确认同步、设备停止和关机请求。QMP 均收到 `guest-shutdown`，进程自然退出 0。独立读回 20 份标记及 2 MiB + 17 字节的源文件，文件系统检查均为 0，DATA 外字节未变。末轮盘摘要 `b0e4fed7a6306c2213db0131a817cc45638ec898c56434603b3181143bed17f7`。

**隔离中断。** 仅在同目录的 `data-55379-1797339235987579000-83/disk.raw` 上复制，最后完整帧显示已接受 32768 字节，未有命令回复或正常关机事件。SIGKILL 后离线 `mdir`、`mcopy` 均返回 0，读得 `replace.bin` 长度 0。`fsck.fat -n` 返回 1，报告脏位和 11 个未引用簇，未修复。副本摘要 `87cd437c56592349ac1085ec2df46dadfe1436c4eec66a81cac6be9a6b41d2fa`，正常盘与原盘不变。此观察只描述一次中断，不能保证 FAT 断电一致性。

**检查与资源。** `xtask check`、206 项常规宿主测试和单独 AT06 通过。拿 T30 中断盘作输入返回 1，指定外部 `--target` 返回 2，均未启动来宾。21 个不同启动 ID 与 VARS 副本，来宾累计 76.009 秒，21 个进程、22 个工具容器与私有套接字均回收，运行目录实占约 246 MiB。独立复核脚本、逐轮 PID、标记、目录及证据见 `target/t32-at21-20261215.Ot5OUR/` 的 `audit.py`、`audit.json` 和运行目录的 `steps.txt`。

### 2.71 T32 同候选自动复验

2026-12-15（Asia/Shanghai），干净提交 `ecae0023260a83f130552d2c47f4763d8d0ddaa2`。按[内部候选交接](delivery.md)离线复验。macOS 27.0.1（26A434）、Apple M5 arm64、nightly-2026-10-13、QEMU 11.1.2、pc-q35-11.1、TCG、1 核 512 MiB，工作台每次 60 秒、安装每次 600 秒。每次全新 UEFI 变量，串行运行，无网络与人工窗口。

**依据与留存位置**

- [首个候选的失败与修复](../devlogs/2026-12.md#2026-12-15-t32-候选复验发现-t09-断言过期)单独留档。`df4d777` 在 T09 帮助与历史重放校验时发现旧清单，实际两次回复相同。修正手写清单并补宿主与串口验证后，`ecae002` 从头执行。下表只使用后者。
- `target/t32-recheck-20261215.RBsiHO/report.md` 为已填写报告。同目录 `trace.tsv` 记录 32 项任务、12 条 FR、24 项 AT 及预期，FR 与 AT 双向对应 59 组。`started.jsonl`、`finished.jsonl`、`runs.json` 按下表组名定位命令、退出码和 `target/xtask-*/steps.txt`。`boots.tsv`、`containers.tsv`、`images.tsv`、`kernels.tsv` 关联 PID、启动 ID、画面目录、磁盘与内核。通过启动目录关联串口、操作 ID、QMP 和独立工具输出。未将原始材料纳入 Git。
- 包位于 `target/xtask-10269-1797340594369880000-0/package/`。镜像 SHA-256 为 `7fe51a66b18b04ea61df3978d178f7f6e29d85a892fa437c858c1e81837a1321`，校验清单 SHA-256 为 `357412286ca6e8cedeabeeae2d222f52e58f2b7dc93c628161ed8cccc9bb4c6c`。两张安装盘与镜像逐字节相同。普通内核 SHA-256 为 `26cb7abe193cef48fecb691dda4c1fd268024b0b3bd3290cdbdd9aefc3589cd2`。
- `target/acceptance-0fftjwzt/` 保留原始表与逐件声明。独立核对 207 份 Git 构建输入、76 个 registry 包和 1 项 Git 依赖，44 份 ESP 声明与 38 份宿主声明。98 份制盘输出的 EFI 和内核读回匹配，其中 17 份普通构建均为上述内核，81 份为各自的 `boot-test`。核对 Alpine 3.25.0 virt x86_64 原 ISO、内核、内存盘和部署脚本。适用范围见[来源与内部使用边界](../governance/licensing-and-sources.md#t31-内部交付材料核对)。
- `xtask check`、全新 dev / release 构建、208 项常规宿主测试、单独 AT06、22 项脚本测试、仓库与架构图校验通过。完整基础套件 77 次启动，T12 的 8 个进程中，QMP 记录 4 次来宾关机和 1 次来宾复位。故障后宿主回收单列。

**自动复验矩阵**

以下 24 行均通过[正式矩阵](../mvp-plan.md#16-验收矩阵与需求追踪)中本轮执行的自动检查。图形检查使用来宾键鼠事件、串口、真实帧与独立读盘，实体键鼠和窗口观察未执行。

| 项目 | 证据组 | 实测结果 |
| --- | --- | --- |
| AT01 | `base` | 同盘冷启动 10 次，每次换用新 VARS，核对内存图和画面。协议不支持、必要响应缺失与无效 framebuffer 均诊断后停止。 |
| AT02 | `base` | 跨扇区写入、UTF-8 文件名、flush 与重开后字节一致。独立 FAT 读回通过，使用 writeback，关闭 snapshot。 |
| AT03 | `host`、`base` | 核对块边界、未对齐修改、只读与写后整盘内容。超时隔离拒绝释放和复用，DATA 外字节未改变。 |
| AT04 | `base`、`resource-cycles` | 页错误、双重错误、分配失败受控停机。队列溢出有计数，普通非法输入后仍可操作。 |
| AT05 | `base`、`demo` | 键鼠创建和冲突拒绝，自动列表与原操作详情一致。独立核对 203 个路径，重开保留原内容。 |
| AT06 | `host-shell`、`shell-equivalence`、`equivalence`、`history` | 宿主、串口、图形端的命令结果与文件副作用一致。覆盖非法命令、缺参、空格路径、满长输入、行编辑与历史。 |
| AT07 | `base`、`layout`、`directories`、`history` | 核对字形、裁剪、焦点、单/双面板、滚动、模态隔离及错误文字。QMP 实际输入与帧、宿主绘制和独立像素检查通过。 |
| AT08 | `directories`、`transfers`、`demo` | 双入口创建、复制、改名与删除通过。核对非空拒绝、显式覆盖、取消无修改、正常关机和只读重开。 |
| AT09 | `host`、`queries` | 验证整数排序、null 置后、稳定顺序与字段选择。未知字段、类型错误或写命令进入管道时，预检拒绝并保留阶段。 |
| AT10 | `previews` | 6 种预览，覆盖长文本截断、二进制、非法编码与字形占位。只读盘 201 项逐个核对，摘要不变。 |
| AT11 | `host`、`history`、`queries`、`recovery` | 两端 4 KiB 输入与百条历史，201 项目录，1000/1001 行、1 MiB 字节边界。第 257 条操作触发淘汰，保留 256 条。 |
| AT12 | `base`、`transfers`、`write-failures`、`status` | 只读、非法路径、缺失对象、冲突、离线与覆盖失败均有具体阶段和副作用。对照盘面验证拒绝与部分修改。 |
| AT13 | `write-failures`、`transfers` | 真实近满卷从 1 个可用簇降至 0，覆盖中途另注入 I/O 失败。核对目标、接受字节、持久化状态及离线读回。 |
| AT14 | `base`、`write-failures` | 文件与卷写回、设备 flush 失败未发布成功。shutdown 与 reboot 被拒，保留首错，仍能查询状态。 |
| AT15 | `base`、`storage-faults` | 主 GPT 损坏仅降级诊断，双表损坏与非法 FAT 拒绝挂载。核对两端查询、拒写及盘面摘要不变。 |
| AT16 | `host`、`device-timeout`、`copy-progress` | 受控隐藏完成和复位确认。确认复位后离线并清零，无法确认时保留 2 份分配和 2 份共享。复制期间两端查询可响应。 |
| AT17 | `resource-cycles`、`history` | 同盘 100 轮复制、删除及资源采样，FAT 精确。内存耗尽受控停机，事件溢出、大目录与长输出均已核对。 |
| AT18 | `m1-measure`、`input-latency` | HPET 采样各 100 次，空闲与复制期 P95 为 14.338 和 29.471 ms，均低于 150 ms。独立重算时序并核对复制成品。 |
| AT19 | `install`、`installed`、`reinstall`、`reinstalled` | 两次安装按字节读回一致。移除介质，两组分别四次单盘启动，核对工作台、操作与原件、正常关机、重开和近满卷失败。 |
| AT20 | `source-as-target`、`nonempty`、`wrong-size`、`bad-source`、`interrupt`、`reject-partial`、`reinstall`、`reinstalled` | 四种拒绝均在写入前停止。中断后无成功回执，拒绝从失败盘启动。独立保留失败盘，另取新盘重装后通过 AT19。 |
| AT21 | `power-cycles`、`installed-cycles` | 开发盘与安装盘各同盘 20 轮正常关机，标记连续、离线文件一致。各另建副本中断复制，正常盘未改变。 |
| AT22 | `demo`、`recovery` | 跨页定位、显式同步、失效引用重验、33 代变更缺口重查、记录淘汰和跨启动 ForeignBoot 均符合预期。 |
| AT23 | `repo`、`tests`、`assets`、`check`、`host`、`dev`、`release`、`package`、`prepare`、`negative`、`demo`、`install` | 干净候选离线构建、演示和安装，独立核对 Git 输入、来源声明、固件与镜像。错误清单摘要返回 1，无验收报告。 |
| AT24 | `status`、`device-timeout` | 正常卷与离线卷核对 system、memory、disks、volumes、inspect。两端查询与实际状态、成功和失败的操作详情一致。 |

**安装、故障与评审边界**

- 首次安装 `target/xtask-17425-1797342797264912000-0/target.raw`，重装 `target/xtask-31727-1797343225730120000-0/target.raw`。各用副本完成 4 次单盘启动、29 帧核对、3 次自然关机与 1 次近满卷故障回收。独立读得 `hello.txt` 与 `archive/kept.txt` 均为原 16 字节。误选源盘、非空、错容量、坏源分别在 identity、blank、identity、source 阶段拒绝，均为 `writes=none`，前后摘要一致。
- 中断盘 `target/xtask-30636-1797343137895344000-0/target.raw` 仅供诊断。QMP 报告已写 12 MiB 时终止来宾。源盘不变，目标前 1 MiB 一致，末扇区仍为零，无成功回执。原路径拒绝重建，启动入口返回 1，未启动来宾。失败盘 SHA-256 为 `5993d047579411ef0a20bbcc579b3db143569857552579a52a057898c0dd571c`。
- 开发盘 AT21 见 `target/xtask-13526-1797342630270678000-0/`，安装盘 AT21 见 `target/xtask-40702-1797343401458611000-0/`。后者直接从重装盘的单一可写副本启动。两次隔离中断均在已接受 32768 字节且尚未回复时发生。离线目标长度均为 0，`fsck.fat -n` 均返回 1。两张末轮正常盘和重装原盘摘要不因中断改变。未修复失败盘，不作断电事务保证。
- AT18 的 `input-latency` 组按来宾 HPET 接收与绘制完成时刻独立复算第 95 个有序样本，负载均值从 5.25 / 5.81 / 5.74 至 3.96 / 5.40 / 5.59。DMA 超时组同时复核 `kernel/src/block_driver.rs` 和 `kernel/src/memory/dma.rs`，未确认停止时拒绝释放。故障限于受控注入。
- 本候选 171 次启动，含 164 个不同的系统启动 ID 和 7 次 Linux Live。仅 `t06-no-hpet` 关闭 HPET。328 帧工作台记录同时通过独立像素与损坏像素拒绝检查。265 个容器、来宾进程和私有套接字均已回收。保留候选材料约 9.29 GiB。另计首轮及定向修复后，自动批次合计 218 次启动、343 个工具容器，`target/` 总实占约 46.1 GiB。[§2.70 预验](#270-t32-安装后-at21-入口预验)单列。
- 本机自动范围未发现未解决的 P0 / P1 或需绕行的 P2。旧候选失败已修复并复验。实体键鼠和窗口观察未执行，未用 M1 人工记录替代。T32 与 M5 尚未作最终通过结论。本轮只核对内部使用材料，未作外部发行、真机或其他宿主验收。

### 2.72 T32 Cocoa 两窗实体键鼠复验

2026-12-20（Asia/Shanghai），在当前 `dev` 文档基线 `2e57e8f5f053fb3c0276ababcff04a3ed369d96c` 上执行 `cargo +nightly-2026-10-13 xtask demo --gui --timeout-secs 600`。运行前 `git status --short --branch -uall` 干净，`git diff --name-status ecae002 HEAD` 仅含文档。自动批次的实际内核候选仍为 `ecae002`，本轮只是文档提交后的人工窗口复验，未接入安装盘。构建出的普通 release 内核 SHA-256 为 `3a1fa5fdb211e9be7da1651a83fb1df2ea36333d5ad0c4ffe49c1a277724281e`。

**运行与检查点。** 成功运行目录为 `target/xtask-79165-1797737471307705000-0/`，`steps.txt` 末尾为 `result=success (scope recorded by action)`。首窗启动 ID 为 `d566b17f0d511c165298aed733f76492`，次窗启动 ID 为 `38a508a42d46ba3edce848799bb1aa47`。首窗由实体键盘输入完整的 `write /data/hello.txt "hello RadishRoot"`，文件列表出现 16 字节 `hello.txt`，写回阶段显示 `SUCCEEDED` 和 `All writeback stages confirmed.`。实体鼠标打开文件区详情，核对原写入 ID 和 `Persistence: confirmed`，Tab 将焦点移到 `Up`，Shift+Tab 返回 `Close` 后 Enter 关闭详情。再次输入同一完整命令，终端返回 `AlreadyExists`、`Last completed: Mount` 与 `Cause: Fat(AlreadyExists)`，实体鼠标打开冲突详情，Esc 关闭后以 `shutdown` 正常关机。

次窗以只读方式打开同一 DATA。实体键盘执行 `ls /data` 与 `cat /data/hello.txt`，独立画面显示 16 字节文本 `hello RadishRoot` 及十六进制 `68656c6c6f20526164697368526f6f74`。宿主预填 `explain d566b17f0d511c165298aed733f76492`，实体键盘用 Shift 产生冒号并追加 `3` 后回车，串口返回 `ForeignBoot`。最后执行 `shutdown`，两窗均自然退出，QMP 记录 `power_exit=natural qmp_guest_reason=verified`。

**独立读盘与留存。** `fat_independent=pass paths=2 bytes=exact fsck_exit=0`，次窗只读重开保持 `readonly_reopen=unchanged`。首窗五份人工检查点帧和次窗四份检查点帧、对应 `.steps`、串口、QMP、VARS、DATA 与独立 FAT 输出均留在上述运行目录。QMP / COM 私有套接字由 xtask 移除，子进程退出码均为 0。此前三次尝试分别因 CUA 合成引号、坐标点击未进入 guest 和超时停止，均保留在 `target/xtask-48645-1797735473566045000-0/`、`target/xtask-51617-1797735605612639000-0/`、`target/xtask-57558-1797735997653395000-0/`，不计入通过结论。

**边界。** 本轮证明了当前候选的实体键盘、实体鼠标、焦点切换、冲突拒绝、只读重开、旧操作隔离及正常关机路径。它不替代 AT01–AT24 自动矩阵、安装后循环、真实硬件、其他宿主或外发发布审查。人工运行之后发现交接手册和运行提示把第二次写入简写成无 payload 命令，实际解析器要求完整 payload，已在本批同步修正 `xtask/src/vm_workbench/demo/manual.rs`、`docs/development/standards.md` 与 `docs/development/delivery.md`，并需对该文本改动做本地静态复核。

### 2.73 T32 当前提交候选自动复核与交接刷新

2026-12-20（Asia/Shanghai），提交 `961543931378544e38516786f8e68750ca58dca5` 在干净工作树上重新生成当前候选。`cargo +nightly-2026-10-13 xtask package --test-boot` 运行目录为 `target/xtask-93291-1797739127498328000-0/`，包内 `source.commit` 为 `9615439`，`source.dirty=false`。`SHA256SUMS` 摘要为 `1d7ed6b74a39fc3d72cdeab6dd38539a27caa8d322a9d800cb24e1782536195a`，`system.img` 摘要为 `4777170279d180049bf81a42cc99aaea0afaa45182cf543e16061382f5e8f0b6`，普通 release 内核摘要为 `3a1fa5fdb211e9be7da1651a83fb1df2ea36333d5ad0c4ffe49c1a277724281e`。交接生成器成功生成 `target/acceptance-b0c74x4e/`，含 `acceptance-report.md` 和 `third-party.tsv`。

**当前候选自动范围。** 基础 `test --vm --timeout-secs 60` 在 `target/xtask-96608-1797739220313993000-0/` 完成 77 次启动并成功退出。随后重跑 headless demo、AT06 shell 等价、AT07 布局、T14 目录、T15 传输中断、T16 预览、T17 资源与历史、T19 查询、AT24 状态、T21 写入故障、T22 恢复、T23 设备超时与复制进度、AT15 存储故障、M1 测量、AT18 输入时延和开发盘 AT21。宿主等价入口 `target/xtask-46918-1797742273499242000-0/` 与来宾等价入口 `target/xtask-46917-1797742277787719000-0/` 均通过。当前候选的空闲 P95 为 13.746 ms，AT18 空闲为 15.172 ms，复制期为 27.234 ms。

**安装与失败矩阵。** 当前包完成新建专用盘安装，运行目录为 `target/xtask-17389-1797741507096427000-0/`，返回 `installed=... sha256=477717...`。移除介质后的独立启动和工作流在 `target/xtask-18490-1797741602873591000-0/` 通过。开发盘 `target/xtask-9795-1797741326253603000-0/` 与安装盘 `target/xtask-27652-1797741701570405000-0/` 均完成 20 次正常关机及隔离中断。`source-as-target`、`nonempty`、`wrong-size`、`bad-source` 和 `interrupt` 五项安装用例分别保留在 `target/xtask-32660-1797741859491583000-0/`、`target/xtask-33172-1797741877902088000-0/`、`target/xtask-34464-1797741952360491000-0/`、`target/xtask-35046-1797741967580362000-0/` 和 `target/xtask-32659-1797742009478318000-0/`，均得到预期失败。中断后重新安装目录为 `target/xtask-37758-1797742084731323000-0/`，重装后的独立启动在 `target/xtask-39029-1797742185122630000-0/` 通过。

**人工窗口边界。** 当前提交在材料生成时尝试两次运行 `demo --gui --timeout-secs 600`，运行目录分别为 `target/xtask-48569-1797742344319184000-0/` 和 `target/xtask-50818-1797742440049860000-0/`。宿主 CUA 原生窗口接口未发现新建的 `RadishRoot-QEMU` 窗口，xtask 随后因宿主权限无法回收 QEMU 进程组而以 `reap` 失败结束。两次均未进入人工检查点，不能计作当前候选的 Cocoa 通过证据。此前 `target/xtask-79165-1797737471307705000-0/` 的实体键鼠成功证据仍有效，但对应 `2e57e8f` 文档基线，不能回填为 `9615439` 的同候选人工证据。后续人工输入续做见[第 2.75 节](#275-t32-当前候选-cocoa-原生窗口复验续做)。

### 2.74 T32 当前候选交接包刷新

2026-12-20（Asia/Shanghai），在干净工作树的候选 `3093a40bf560ee661c4c40f827426b0a05feae7f` 上运行 `cargo +nightly-2026-10-13 xtask package --test-boot`。运行目录为 `target/xtask-71634-1797743729939253000-0/`，包内 `manifest.json` 记录 `source.commit=3093a40bf560ee661c4c40f827426b0a05feae7f`、`source.dirty=false`。`SHA256SUMS` 摘要为 `74dd7b9ba09feb73a48ce4f84c44b9eac1e98c7d3b04ab0d413fdd9e90cd2839`，`system.img` 摘要为 `198278de17ccb0cdfb82e24b8a43d4d182ae846b79e75d0585b1e4ad96b08ed8`。交接生成器成功生成 `target/acceptance-3tzf57s0/`，含 `acceptance-report.md` 和 `third-party.tsv`。

本轮只重新生成候选 `3093a40` 的启动验收包和交接材料。`a150acc`、`3093a40` 未改变运行时代码，后续 `d2c30d6` 只记录本节材料。完整 AT01–AT24 自动矩阵、安装后回归和旧交接材料仍绑定 `9615439`，保留在[当前候选自动复核](#273-t32-当前提交候选自动复核与交接刷新)及其运行目录中。本节不把两个候选的包、人工观察或自动报告拼成同一候选结论。本节生成时当前提交 Cocoa 窗口仍未进入检查点，后续同候选实体输入证据见[第 2.75 节](#275-t32-当前候选-cocoa-原生窗口复验续做)。

### 2.75 T32 当前候选 Cocoa 原生窗口复验续做

2026-12-20（Asia/Shanghai），为保持自动矩阵和人工窗口的候选身份，在隔离临时副本 `/private/tmp/radishroot-cocoa-9615439-rass3K/repo/` 固定到 `961543931378544e38516786f8e68750ca58dca5` 运行 `cargo +nightly-2026-10-13 xtask demo --gui --timeout-secs 600`。副本通过 `work` 符号链接复用既有本地资源，未改动工作区候选文件。

**首轮。** `/private/tmp/radishroot-cocoa-9615439-rass3K/repo/target/xtask-35637-1797749101962052000-0/` 中 QEMU Cocoa 窗口实际出现。坐标点击后尝试释放鼠标的组合键被 guest 接收为输入，串口先记录 `RR:T10:STEP reset`，随后状态变为 `InputUnavailable`。运行器经任务私有 QMP 结束进程，末尾为 `result=failure kind=qmp exit=1 detail=missing or wrong guest SHUTDOWN event`。该轮没有进入人工检查点，不能计为 Cocoa 通过。

**第二轮。** `/private/tmp/radishroot-cocoa-9615439-rass3K/repo/target/xtask-42623-1797749347635531000-0/` 中 QEMU Cocoa 窗口正常显示工作台，普通字符、坐标点击和鼠标按钮事件均能到达 guest。尝试 `shift+r`、`shift+apostrophe` 和 `Caps_Lock` 后，输入轨迹仍为无 Shift 修饰位的 `key other ... 0`，大写字母退化为小写，未产生人工清单要求的 `text 34` 双引号 Shift 证据。无法输入精确的 `write /data/hello.txt "hello RadishRoot"`，因此未提交命令、未进入 `demo-automatic-file` 检查点。运行器最终以 `result=failure kind=timeout exit=124` 在 600017 ms 后停止 QEMU，未产生 guest 正常关机事件。

**实体输入续做。** 在用户接管实体键盘后，运行 `/private/tmp/radishroot-cocoa-9615439-rass3K/repo/target/xtask-54377-1797750242605482000-0/` 完成了首窗全部人工动作，但因重复打开原写入 `Details`，记录包含 3 次详情而合同要求总计 2 次，运行器以 `demo conflict lost refusal, original ID or side effects` 拒绝该轮。该轮揭示的是操作次数问题，不改变产品路径结论。

随后在同一隔离副本、同一候选上重跑，运行目录为 `/private/tmp/radishroot-cocoa-9615439-rass3K/repo/target/xtask-58060-1797750569490371000-0/`。实体键盘和鼠标完成首窗精确写入、原写入详情、Tab 聚焦 `Up`、Shift+Tab 后 Enter 关闭、`AlreadyExists` 冲突及冲突详情。第二窗用同一 DATA 只读重开，列表显示 `hello.txt`，`cat /data/hello.txt` 读回 16 字节 `hello RadishRoot`，实体键盘追加 `:3` 查询当前启动的旧操作并得到 `Operation belongs to a different boot.`，随后正常关机。运行器最终报告 `result=success`，并通过 `independent FAT` 精确读回、`readonly_reopen=unchanged` 和 `power_exit=natural qmp_guest_reason=verified`。首窗五份、次窗四份检查点的 `.steps`、PPM、串口、QMP、DATA 和独立读盘输出均已保留在该目录。

**结论与边界。** 当前候选 `9615439` 的 Cocoa 原生窗口人工检查点、两窗独立读盘和同一 DATA 只读重开已通过，候选身份与自动矩阵保持一致。旧基线 `2e57e8f` 的实体键鼠证据仍单列，不能与本轮拼接。该证据不替代 AT01–AT24 自动矩阵、安装后循环、真实硬件、其他宿主或外发发布审查，最终审查结论见第 2.76 节。

### 2.76 T32 当前候选最终交付审查

2026-12-20（Asia/Shanghai），在候选 `961543931378544e38516786f8e68750ca58dca5` 的自动、安装、失败矩阵、安装后 AT21 和 Cocoa 原生窗口证据齐备后，按 [T32 契约](../mvp-plan.md#t32-完整候选端到端复验与交付审查)逐项完成最终交付审查。填写后的候选报告副本保存在 `target/acceptance-b0c74x4e-final/acceptance-report.md`，原始交接表 `target/acceptance-b0c74x4e/acceptance-report.md` 保持空白，未被覆盖。

**逐项结论。** AT01–AT24 共 24 项均有候选绑定的通过证据。自动证据引用第 2.73 节的当前候选运行目录，安装与失败用例引用同节的专用目录，安装后 AT21 同时覆盖开发盘和安装盘的 20 轮正常关机与隔离中断，人工项引用第 2.75 节的实体键鼠运行目录 `/private/tmp/radishroot-cocoa-9615439-rass3K/repo/target/xtask-58060-1797750569490371000-0/`。报告逐项保留 AT 编号、FR 关联、证据入口和结论，不把旧基线 `2e57e8f` 或候选 `3093a40` 的材料并入本候选。

**人工与失败边界。** 首轮实体输入因重复打开 `Details` 超出清单合同而被运行器拒绝，已在报告中记录且不计入通过结论。随后同一候选的重跑完成精确写入、原写入详情、焦点切换、`AlreadyExists` 冲突、冲突详情、只读重开、16 字节独立 FAT 读回、当前启动隔离查询和自然关机，运行器报告 `result=success`、`independent_FAT=exact`、`readonly_reopen=unchanged`。未发现未解决的 P0 / P1。

**最终结论。** T32 当前候选本地最终交付审查通过，M5 本地验收条件满足。该结论覆盖固定 QEMU / TCG 环境、安装和候选报告中的验证范围，不扩展为真实硬件、其他宿主、远端 CI、合并、推送、发布或部署结论。对外动作仍需单独授权。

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

## 3. 安装影响与清理边界

| 动作 | 写入与资源影响 | 恢复 / 清理方式 |
| --- | --- | --- |
| 安装指定 nightly 和组件 | 写入 `~/.rustup/toolchains/` 与下载缓存；可能占用数 GiB，实际以下载清单为准 | 保留现有 1.96.0 / 1.97.1 与默认设置；仅在确认未被其他项目使用时移除本任务新增工具链 |
| 正常 Homebrew 安装 QEMU | 写共享 `/opt/homebrew`；23 项新增、4 项升级、3 项复用；默认 OpenSSL 与共享 CA 发生变化，详见第 2.3 节 | 保留受影响旧 keg / 配置及状态记录，不自动清理；卸载 QEMU 不等于回滚依赖，按第 2.4 节逐项评估恢复 |
| 构建 Linux 工具镜像 | OrbStack 镜像存储、构建缓存、包索引及专用输出目录产生写入 | 记录项目镜像 ID / digest 和容器 ID；退出本任务容器，仅清理归属明确的资源，不执行全局 prune |
| T29 Linux Live 安装验证 | 已授权的 ISO 缓存、提取物、独立源副本与每轮新建的 1 GiB 目标盘 | 运行结束关闭 QEMU，保留原包、专用盘及日志。清理时按[本轮清单](#267-t29-linux-live-安装与目标保护)单独确认归属，不批量清理工作区 |
| T30 安装失败与独立启动 | 仅新建源与安装盘副本、故障盘及新空白重装盘 | 按[运行索引](#268-t30-安装失败与独立启动验收)保留失败盘、重装盘与读盘证据，不自动覆盖或清理 |
| T31 内部交接 | 生成独立打包目录、声明索引和待填报告 | 按[交接记录](#269-t31-内部交付材料与复验报告)保留同一轮包、读回与报告，单独确认后才清理 |
| 后续制盘 / VM 验证 | 每份 raw 逻辑容量 1 GiB，副本数与实际占用另记；每次运行有独立 VARS 和日志；guest 基线 1 vCPU / 512 MiB，宿主另有仿真开销 | 仅使用仓库忽略目录内的任务普通文件，不挂宿主物理盘；结束关闭任务进程，保留失败副本时记录路径 |

本次预演对应的 27 项新增 / 升级制品，registry 大小元数据合计下载 **155,783,479 字节**、安装大小 **879,078,127 字节**，约 156 MB / 879 MB；不包含三项既有依赖，不需要第二套 Homebrew / portable Ruby。QEMU 本体为 113,262,802 / 728,988,917 字节（下载 / 安装）。已核对各平台 manifest 的制品 digest，未下载软件归档；这是制品容量估计，不是净磁盘增量，另需保留旧 keg、下载缓存、临时目录和恢复材料空间。

Rust 与 QEMU 下载安装的 10–30 分钟仍只是未测量预算。此前 Debian 构建由 BuildKit 报告基础元数据阶段 37.2 秒、安装 RUN 阶段 29.2 秒；这些分阶段时间受网络与缓存影响，不是完整构建计时或固定预算。安装前列出包管理器实际解析的新增 / 升级项、总下载量与磁盘需求；不运行全局 upgrade，不改变 shell 配置或现有 Docker 默认 context。

Limine 二进制与 Rust crate 已按第 2.11 节单独授权配对；T03 内存 / 设备、T04 GPT 与 T05 FAT 依赖已按第 2.12–2.14 节单独授权引入，T06 的既有 x86_64 中断 ABI 特性按第 2.17 节授权启用；T07 图形 / 输入及宿主 runner 的依赖与资源另见 [T07 实施契约](../mvp-plan.md#t07-实施契约与验证方案)，授权和执行状态统一见 current，不包含在以上宿主工具安装集内。T01 最小 no_std 编译不需要先安装所有 T02–T05 依赖；形成引导镜像前必须完成 Limine 协议修订、资产哈希与许可核对。当前 raw / UEFI 方向不预装 xorriso、NASM、完整 LLVM 或 Linux Live 介质，确有实现需要时再补具体版本。

此前仅在本地工具镜像引入 Debian 基础系统与五包，仓库保存构建配方及文本清单，不提交第三方二进制。已按[许可与来源策略](../governance/licensing-and-sources.md)登记；Rust nightly 已安装并记录来源 / 随包许可，见第 2.9 节；QEMU / EDK II 已在本机安装并读取许可，见第 2.8 节。QEMU formula 的 GPL-2.0-only 不覆盖所有附带固件，EDK II 依据其 `edk2-licenses.txt` 单独记录。本表不是分发许可结论，也不承诺打包这些宿主工具。

## 4. 分层验证方案

以下是分层验收要求。Debian 签名 / 快照策略与模拟求解已有第 2.5 节证据，工具镜像安装及 CLI 可运行性已有第 2.6 节证据；工具文件操作、独立读取及五类损坏检测已有第 2.7 节证据；QEMU 安装后的 CLI、链接、OpenSSL 与固件核验已有第 2.8 节证据；Rust nightly 的版本、组件、target 与链接器核验已有第 2.9 节证据。第 2.10 节补齐 T01 工程编译、宿主检查和独立 ELF 证据，第 2.11 节补齐 T02 真实引导，第 2.12 节补齐 T03 内存 / PCI / HAL，第 2.13 节补齐 T04 块存储 / GPT，第 2.14 节补齐 T05 FAT，第 2.15–2.16 节记录 M0 收口，第 2.17 节补齐 T06 异常 / 时钟 / 循环，第 2.18 节补齐 T07 图形 / 输入 / 窗口，第 2.20 节补齐 T08 共享文件服务，第 2.21 节补齐 T09 命令与串口输入，第 2.22 节补齐 T10 共享工作台，第 2.23 节补齐 T11 自动联动，第 2.24 节补齐 T12 正常同步与电源；其余未执行的项目不能勾为通过。安装完成与业务实现完成分开验收。

| 层次 | 方法与通过条件 | 失败处理 / 证据边界 |
| --- | --- | --- |
| 安装前身份核对 | Rust 日期 manifest 与组件可用；正常 Homebrew 重新预演匹配第 2.2 节版本 / revision / rebuild / bottle 哈希和 23 / 4 / 3 动作，明确共享默认 OpenSSL / CA 影响；Debian 平台 digest、快照签名经实际 apt / sqv 策略验证，包身份及求解匹配 | 缺包、哈希不符、版本漂移或额外安装 / 重装项则停在该项；不自动换源或选 latest，先列出差异 |
| Rust 工具可运行 | 显式 `cargo +nightly-2026-10-13 -V` / `rustc +nightly-2026-10-13 -Vv`，核对已装 target / 组件及 rust-lld | 避免 `RUSTUP_TOOLCHAIN=1.96.0` 干扰；不改用户全局默认；版本输出仅证明工具可执行 |
| QEMU 功能枚举 | `qemu-system-x86_64 --version`、`-machine help`、`-accel help`、`-display help` 与 `qemu-img --version`；记录实际支持的精确 pc-q35-* 名称、TCG 和显示后端 | 功能枚举核对 pc-q35-11.1 / TCG，实际显示交互依据 [Cocoa 实测](#235-m1-候选-cocoa-预填复验)及 [T27 无窗口重放](#265-t27-开发镜像候选与覆盖审查)。缺少要求的后端时报错。 |
| 宿主链接与共享影响 | 安装授权后核对 QEMU / libssh 的 `otool -L`、递归库 / LC_RPATH / 脚本来源，核对 libssh 使用 OpenSSL 4、既有 OpenSSL 3 路径仍有效；共享收据 / 链接变化与计划一致，按风险补共享工具及 CA 影响检查 | 元数据 ABI 标记不能替代运行证据；不能全局屏蔽反向依赖检查来宣称安全；失败时保留共享差异并按第 2.4 节处理；先确认归属，不盲目回写或批量卸载 |
| 固件核对 | 读安装包 descriptor、许可证、两个文件尺寸与 SHA-256；代码只读，VARS 每次从模板复制 | 描述文件与实体路径不一致、架构不符则失败；不能用“有 .fd”证明可启动 |
| Linux 工具可运行 | 在项目专用 ARM64 容器读取 dpkg 精确包版本、sgdisk / mkfs.fat / mtools 版本；记录基础与最终镜像 digest、完整包清单 | 不进入其他项目容器；没有目标包不得报告环境就绪；不使用 privileged 或透传宿主设备 |
| 工具制镜像验证 | 只对新建普通文件生成规划中的 1 GiB / 512 字节扇区 GPT、128 MiB FAT32 ESP 和 DATA；检查主备 GPT、边界及 FAT；合成文件复制后用独立读取路径对照内容哈希 | 不把制盘工具成功当作内核持久化通过；读盘前确保无活动 guest，不自动修复损坏样本 |
| T01 工程验证 | 实现获授权后建立真实 Cargo workspace 和入口；干净输出目录编译 x86_64-unknown-none 最小 no_std 内核，确认 ELF x86_64；宿主与内核依赖图隔离，记录实际 features / lockfile | 不能用宿主 cargo check 或版本输出替代裸机编译；无入口时不建占位成功检查 |
| T02–T05 / M0 | 固定精确机器名、CPU / 设备参数、TCG、固件及镜像哈希；取得引导、写入、flush、重启读回、宿主独立校验与失败证据 | 依 MVP 的 T / AT 执行；UEFI 启动画面、最小编译或模拟器通过均不能替代 M0 完成 |

ARM64 宿主模拟 x86_64 使用 TCG，硬件虚拟化要求宿主与 guest 架构匹配；不以 ARM64 容器可运行推断 x86_64 guest 已验证。[UTM 架构说明](https://docs.getutm.app/settings-qemu/system/)、[QEMU 加速器与能力枚举](https://www.qemu.org/docs/master/system/introduction.html)

## 5. 盘点限制与复核入口

本机事实来自 `uname` / `sw_vers`、`command -v`、rustup installed 查询、已有 rustc / cargo / rust-lld 的版本输出、应用 Info.plist、`file` / `strings`、固件 descriptor / `shasum` / 文件尺寸，以及 Docker 格式化只读 API。新增核对包括 Docker / GHCR registry JSON、固定官方配方与 AST、签名快照索引、包路径 HEAD、本地安装收据，以及固定 Debian 容器的 sqv / APT 更新、负向检查、模拟求解和派生工具镜像的包体 / 安装 / CLI 证据。2026-10-19 补充 GPT/FAT 普通文件制盘、宿主独立解析、原始 CRC / 文件哈希及五类损坏副本的实际证据。UTM 动态库字符串不是独立 QEMU 的运行结果；本机性能与完整产品行为仍未验证；nightly 的 T01 实际编译 / 链接见第 2.10 节，T02 guest 引导见第 2.11 节；用户安装后的 QEMU / 固件核验见第 2.8 节，Rust 工具链核验见第 2.9 节。

早期 Homebrew 的 `list --versions` 即使设置 NO_AUTO_UPDATE 仍尝试刷新 API，代理失败后改用只读 Cellar；这不是安装清单查询成功的证据。2026-10-19 采用任务专用缓存、官方 API 和实际 dry-run 成功取得当前计划。首次联网受沙盒代理限制，为同一元数据目标取得权限后成功；未安装工具或修改全局代理。Docker API 和 sysctl 的早期权限限制仍按原记录解释，不据此补填硬件性能。

`install --dry-run` 仍经过 `perform_preinstall_checks`，可能创建缺失目录或准备 portable Ruby，不能一概视作零写入命令。安装前预演先读本机源码，确认所需共享目录与 portable Ruby 已存在后执行；任务缓存、日志和临时文件产生写入。预演前后 Homebrew commit、全部 40 份安装收据 SHA-256、424 条已采集共享链接与目录存在性完全一致，当时 qemu Cellar 和 `/opt/rrt01` 均未出现。此检查覆盖上述对象，不能扩大为全磁盘字节不变证明。

本地公开证据保存在忽略目录 `evidence/t01-homebrew-20261019-19ad0a5/`：官方 API、七份配方原文、27 份 registry manifest、dry-run / info 输出、已装库链接、前后基线与摘要，连同缓存实际占盘约 40 MiB。临时脚本仅用于安装前盘点，不是项目安装入口；该预演没有下载 bottle / 源码归档、读取钥匙串、安装 / 更新 / 卸载 / 链接操作或后台资源。旧 AST / 专用前缀分析保留为历史；当前方案见第 2.2–2.4 节，安装后的事实以第 2.8 节为准。
