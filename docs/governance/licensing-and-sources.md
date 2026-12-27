---
maintenance: normative
---

# 许可与来源策略

## 原创内容

原创软件、构建工具和文档采用 [RadishRoot Source-Available License 1.0](../../LICENSE)。个人和组织可为研究、开发和内部评估下载、构建、私有修改，并在自有的模拟器、虚拟机或实机上运行。生产部署、对外服务及含原创内容的源码、镜像或安装介质再分发需书面授权。

正式发行按实际链接、打包和镜像组成逐项核对来源、归属、许可文本及对应源码等义务。

## 第三方材料

引入时记录项目 / 资产、官方来源、精确版本或 commit、许可证、功能开关、修改情况、必要声明和拟分发位置。Rust 库、引导程序、OVMF、Linux Live 内容、字体、图标分别核对；源代码许可不能自动代表二进制介质可按相同方式分发。

版本未冻结前只保存候选与验证计划。下载、安装或新增资产按实际授权；不能将公开可访问视为可自由再分发。正式引入后建立 third-party 清单，禁止现在填入未使用组件的虚假合规结论。

## 家族参考与本文来源

本次只读参考本机 `~/Code/` 下 RadishLedger、RadishFlow、RadishLex、RadishMemory、RadishAxiom、RadishNexus 和 RadishX 的 README、协作 / 开发 / 状态文档与部分工程入口，抽取共通习惯并在本项目重新表述。兄弟文档不是本项目隐式配置，不跨目录写回，也不迁入完整实现。

视觉参考为 RadishX `docs/design/family-ui/README.md` 的 v26.7.3 Workbench 原则；本地映射由本项目维护，升级需主动复核。外部参考截图、字体或图片不得直接当交付素材。

`docs/assets/ui-layout.png` 来自本对话为原始项目规划制作的布局示意，仅作信息结构参考，不是正式产品界面截图。本次保留原图，不将其配色当作已冻结的 family-ui 映射。

组件官方参考链接集中在 [MVP 规划](../mvp-plan.md)第 19 节。文档重排没有证明任何依赖组合已经可编译或运行。

2026-10-14 治理补全只读参考 Radish、RadishMind、RadishCatalyst、RadishFlow、RadishAxiom；相关路径、HEAD 与采用 / 排除理由见 [ADR 0002](../adr/0002-repository-foundation.md)。按原则重新组织本项目文件，没有整包迁入兄弟代码、测试、素材或 LICENSE；HEAD 仅标记参考时点，工作树内容不是依赖锁。

CI 使用 GitHub 官方 actions/checkout v4.2.2，固定 commit `11bd71901bbe5b1630ceea73d27597364c9af683`，上游为 MIT：[release](https://github.com/actions/checkout/releases/tag/v4.2.2)、[LICENSE](https://github.com/actions/checkout/blob/v4.2.2/LICENSE)。2026-10-14 已由 GitHub hosted runner 获取并执行，真实 Actions 证据见[月度日志](../devlogs/2026-10.md)；本地未执行该 Action。它仅用于 CI，不进入系统镜像。宿主已有 Python 标准库用于治理检查，无新增 pip 依赖；它不是 guest 运行依赖。任何后续打包分发须按实际清单重新核对。

## 本地开发工具清单

2026-10-14 在用户授权下构建本地 Debian 工具镜像，实际身份与包体 / 包清单证据见[开发环境第 2.6 节](../development/environment.md)。用途限宿主侧 ARM64 GPT/FAT 开发工具，不是 RadishRoot guest 组件；没有源码补丁、自行编译或改变 Debian 包的编译开关，包按精确版本原样安装。没有将 `.deb`、容器层或工具二进制提交仓库，也没有推送 / 分发镜像。

| 已使用材料 | 固定来源 / 版本 | 本次读取的许可声明与保留位置 |
| --- | --- | --- |
| Debian 基础系统（78 包） | `debian@sha256:a2ca65377c251208de42e1a2722cb949211236c161b634f6f3663754e2d06850`；[原始版本清单](../../tools/debian-image/base-packages.tsv)来自官方构建来源 `cf1f4a45447842b45e9952e0f018ae734a7341c7` | 基础系统没有统一覆盖全部包的许可证；沿用包内 `/usr/share/doc/*/copyright` 和 `/usr/share/common-licenses`，本轮未逐项重审基础 78 包许可 |
| [gdisk / gptfdisk](https://sourceforge.net/projects/gptfdisk/) | Debian ARM64 `1.0.10-2+b1` | 该版本 Debian copyright 声明 LGPL-2.0+；保留 `/usr/share/doc/gdisk/copyright` |
| [dosfstools](https://github.com/dosfstools/dosfstools) | Debian ARM64 `4.2-1.2` | GPL-3+；src/blkdev 部分声明 public-domain；保留 `/usr/share/doc/dosfstools/copyright` |
| [GNU mtools](https://ftp.gnu.org/gnu/mtools/) | Debian ARM64 `4.0.48-1` | copyright 声明 GPL-3，手册部分 GFDL-1.1；保留 `/usr/share/doc/mtools/copyright` |
| [ncurses / libncursesw6](https://invisible-mirror.net/archives/ncurses/) | Debian ARM64 `6.5+20250216-2` | MIT/X11，列明部分 X11 / BSD-3-clause；保留 `/usr/share/doc/libncursesw6/copyright` |
| [popt / libpopt0](https://ftp.osuosl.org/pub/rpm/popt/releases/popt-1.x/) | Debian ARM64 `1.19+dfsg-2` | 主体 expat，翻译部分 public-domain，Debian 包装 GPL-2+；保留 `/usr/share/doc/libpopt0/copyright` |

五包来自 `20261005T000000Z` Debian snapshot，包体 SHA-256 以 [packages.tsv](../../tools/debian-image/packages.tsv) 为单一构建输入；镜像内完整 83 包清单为 `/usr/local/share/radishroot-debian-tools/packages.tsv`。上述许可标识按实际包内 copyright 记录，保留原声明与署名，不将摘要当作全部文件或未来发行的许可结论。若将来对外分发，再按实际产物处理相应源码、许可文本和归属义务；本地工具构建不替代 RadishRoot 原创许可证选择。

### 本机 QEMU 与随包固件

2026-10-19 用户通过正常 Homebrew 安装 QEMU 11.1.2；本轮只读核对实际收据、SBOM、运行与固件文件，结果见[开发环境第 2.8 节](../development/environment.md)。用途限宿主侧仿真工具；未向仓库复制 QEMU / 固件二进制，未启动 guest，未打包或分发这些材料，也未自行修改 / 编译。

| 已安装材料 | 来源 / 身份 | 实际读取的许可与保留位置 |
| --- | --- | --- |
| QEMU 11.1.2，revision 0 / bottle rebuild 0 | 官方 homebrew/core 的 arm64_golden_gate bottle；SBOM 根制品 SHA 与环境清单候选相符，收据声明 poured_from_bottle。上游 [QEMU v11.1.2](https://github.com/qemu/qemu/tree/v11.1.2) | keg 内 LICENSE 说明模拟器整体为 GPL version 2、源码文件另有兼容声明，且固件具有单独许可；保留 LICENSE、COPYING、COPYING.LIB 和 sbom.spdx.json，不以单一 formula 标识覆盖所有文件 |
| QEMU 随包 EDK II x86_64 code / VARS | 以安装包 descriptor、文件尺寸与环境清单的 SHA-256 识别；上游 [pc-bios README](https://github.com/qemu/qemu/blob/v11.1.2/pc-bios/README)为来源说明，不能代替已装字节身份 | `share/qemu/edk2-licenses.txt` 中 EDK II / OvmfPkg 声明 BSD-2-Clause-Patent，另含 MIT、历史许可、SoftFloat、OpenSSL / SSLeay 等声明；保留完整文本，不将汇总内容全部推定为这两份固件的实际链接组成 |

其余 29 项 Homebrew 运行依赖的实际版本与包收据已记录在环境证据中，本轮没有逐项完成分发许可审查。许可证摘要仅记录本机工具来源；未来若分发 QEMU、固件或其他依赖，须按实际制品重新处理许可、源码与归属义务。宿主 OpenSSL 4 与固件内嵌密码库属于不同材料，不能用宿主版本推断固件的库版本或许可。

T12 仅核对 [QEMU v11.1.2 ACPI 构表](https://github.com/qemu/qemu/blob/v11.1.2/hw/i386/acpi-build.c)、[ACPI 控制](https://github.com/qemu/qemu/blob/v11.1.2/hw/acpi/core.c)及 [ICH9 LPC](https://github.com/qemu/qemu/blob/v11.1.2/hw/isa/lpc_ich9.c)的固定平台协议：S5 类型、FADT reset GAS、guest 电源事件。构表文件声明 GPL-2.0-or-later，LPC 文件为 MIT；core 文件保留原 LGPL-2.1-or-later 及 2012 年后贡献 GPL-2.0-or-later 的区分。未复制、修改或分发上游代码 / 二进制，仅按协议编写本项目适配和边界测试；使用锁定宿主工具，不改变其许可记录。

### 本机 Rust nightly 工具链

2026-10-19 用户安装 `nightly-2026-10-13-aarch64-apple-darwin`，本轮只核对工具与文件，未编译、修改或分发 Rust 材料。来源为此前核对的 [Rust 官方日期清单](https://static.rust-lang.org/dist/2026-10-13/channel-rust-nightly.toml)；已装七项组件的版本、归档 URL 和摘要与该清单一致，实际 rustc commit 为 `e9bbadf6824e65b3583c2dda3a0926ec76df9143`，链接器为 LLD 23.1.3。详细身份与核验边界见[开发环境第 2.9 节](../development/environment.md)。

随包 `share/doc/rust/README.md` 声明 Rust 主体使用 MIT / Apache-2.0，部分材料适用其他许可；完整归属由 `COPYRIGHT.html`、`COPYRIGHT-library.html` 与 `licenses/` 文本记录，已在忽略证据目录中保留。该摘要不将所有组件、LLVM 或未来静态链接进内核的库归为同一许可。2026-10-19 仅登记本机工具来源。2026-10-25 的 T01 已使用该工具链与预编译 core 生成本地静态 ELF；两个本地包没有 crates.io / Git 依赖，未复制第三方源代码或分发产物。实际发行时仍须按最终组成补齐许可及归属，不把工具来源记录或本地链接成功当作完整分发审查。

## T02 已引入的引导组件

2026-10-25 按用户明确授权引入下表，完成真实构建、UEFI 启动及串口负向验证。源码和二进制均未做上游补丁；本地适配代码独立实现。Cargo.lock 保存 registry 包摘要，[引导 manifest](../../tools/boot/manifest.tsv)保存 Limine 归档、EFI、许可文件及已有工具 / 固件摘要；这些身份不由随手下载的 latest 替代。

| 材料 | 官方来源 / 精确身份 | 使用方式与声明 |
| --- | --- | --- |
| Limine 引导器 | [v12.9.4](https://github.com/Limine-Bootloader/Limine/releases/tag/v12.9.4)，limine-binary.tar.xz；对应协议 commit `3a0526b700e356f0eac1b71a77697b3fd1c707a3`，base revision 6 | 使用原始 BOOTX64.EFI；主体 BSD-2-Clause，完整 LICENSE 与 3RDPARTY.md 从同一归档校验后随 ESP `/licenses/` 保存。3RDPARTY.md 包含其他实际声明，不以主体许可覆盖它们 |
| limine Rust 绑定 | [limine-boot-rust](https://github.com/robotman2412/limine-boot-rust)，[crate 0.6.5](https://crates.io/crates/limine/0.6.5) | MIT OR Apache-2.0；选择 MIT，default-features=false；仅协议请求 / 响应，无 std 或 allocator；[原 MIT 文本](../../tools/boot/licenses/limine-0.6.5.txt) |
| UART 驱动 | [rust-osdev/uart_16550](https://github.com/rust-osdev/uart_16550)，[crate 0.9.0](https://crates.io/crates/uart_16550/0.9.0) | MIT OR Apache-2.0；选择 MIT，default-features=false；使用 PIO 与有界非阻塞发送，不使用 TTY 无界等待；[原 MIT 文本](../../tools/boot/licenses/uart_16550-0.9.0.txt) |
| bitflags | [bitflags/bitflags](https://github.com/bitflags/bitflags)，[crate 2.13.2](https://crates.io/crates/bitflags/2.13.2) | UART 必要传递依赖；MIT OR Apache-2.0，选择 MIT；[原 MIT 文本](../../tools/boot/licenses/bitflags-2.13.2.txt) |

三份 crate MIT 文本来自已按 Cargo.lock 校验的包内 LICENSE-MIT，仅为原 limine 文本补齐缺失的末尾 LF，其余字节不变；作为署名材料保存并放入 ESP `/licenses/`；没有整包源码进入仓库。Limine 原始文件保留在忽略的 work/t02-assets，归档内容使用固定成员白名单与尺寸 / 哈希校验，不使用不受约束的 tar 解包。EFI 及 crate 制品未对外分发。

既有 QEMU / EDK II 固件与 Debian 容器工具仍仅为本地验证工具；固件不进入开发盘，完整声明保留在既有安装环境。Rust core / compiler_builtins 等工具链组成仍按前节来源记录；本批本地验证不替代未来发行的完整材料清单、原创许可选择及分发审查。

## T03 已引入的内存与设备组件

2026-10-25 按用户授权增加 19 个 registry 包，保留 T02 既有包版本；Cargo.lock 现在包含 2 个本地包及 22 个外部包。上游源码未修改；本地仅实现平台适配。直接依赖固定 x86_64=0.15.5（仅 instructions）、linked_list_allocator=0.10.6（无 use_spin）、virtio-drivers=0.13.0（无默认 feature），限定 target_os=none。宏 / 构建依赖在宿主执行，不作为 guest 的 std 运行库；具体传递 features 与 checksum 由本次 metadata / tree / lockfile 共同记录。

| 包 / 精确版本 | 官方仓库 | 上游许可与本次保留 |
| --- | --- | --- |
| bit_field 0.10.3 | [bit_field](https://github.com/phil-opp/rust-bit-field) | Apache-2.0/MIT；选择 MIT；[完整文本](../../tools/boot/licenses/bit_field-0.10.3.txt) |
| const_fn 0.4.12 | [const_fn](https://github.com/taiki-e/const_fn) | Apache-2.0 OR MIT；选择 MIT；[完整文本](../../tools/boot/licenses/const_fn-0.4.12.txt) |
| enumn 0.1.14 | [enumn](https://github.com/dtolnay/enumn) | MIT OR Apache-2.0；选择 MIT；[完整文本](../../tools/boot/licenses/enumn-0.1.14.txt) |
| linked_list_allocator 0.10.6 | [linked_list_allocator](https://github.com/phil-opp/linked-list-allocator) | Apache-2.0/MIT；选择 MIT；[完整文本](../../tools/boot/licenses/linked_list_allocator-0.10.6.txt) |
| log 0.4.34 | [log](https://github.com/rust-lang/log) | MIT OR Apache-2.0；选择 MIT；[完整文本](../../tools/boot/licenses/log-0.4.34.txt) |
| proc-macro2 1.0.107 | [proc-macro2](https://github.com/dtolnay/proc-macro2) | MIT OR Apache-2.0；选择 MIT；[完整文本](../../tools/boot/licenses/proc-macro2-1.0.107.txt) |
| quote 1.0.47 | [quote](https://github.com/dtolnay/quote) | MIT OR Apache-2.0；选择 MIT；[完整文本](../../tools/boot/licenses/quote-1.0.47.txt) |
| rustversion 1.0.23 | [rustversion](https://github.com/dtolnay/rustversion) | MIT OR Apache-2.0；选择 MIT；[完整文本](../../tools/boot/licenses/rustversion-1.0.23.txt) |
| safe-mmio 0.3.2 | [safe-mmio](https://github.com/google/safe-mmio) | MIT OR Apache-2.0；选择 MIT；[完整文本](../../tools/boot/licenses/safe-mmio-0.3.2.txt) |
| syn 2.0.119 | [syn](https://github.com/dtolnay/syn) | MIT OR Apache-2.0；选择 MIT；[完整文本](../../tools/boot/licenses/syn-2.0.119.txt) |
| syn 3.0.9 | [syn](https://github.com/dtolnay/syn) | MIT OR Apache-2.0；选择 MIT；[完整文本](../../tools/boot/licenses/syn-3.0.9.txt) |
| thiserror 2.0.21 | [thiserror](https://github.com/dtolnay/thiserror) | MIT OR Apache-2.0；选择 MIT；[完整文本](../../tools/boot/licenses/thiserror-2.0.21.txt) |
| thiserror-impl 2.0.21 | [thiserror-impl](https://github.com/dtolnay/thiserror) | MIT OR Apache-2.0；选择 MIT；[完整文本](../../tools/boot/licenses/thiserror-impl-2.0.21.txt) |
| unicode-ident 1.0.27 | [unicode-ident](https://github.com/dtolnay/unicode-ident) | (MIT OR Apache-2.0) AND Unicode-3.0；选择 MIT；[完整文本](../../tools/boot/licenses/unicode-ident-1.0.27.txt)，另保留 [Unicode 声明](../../tools/boot/licenses/unicode-ident-1.0.27-unicode.txt) |
| virtio-drivers 0.13.0 | [virtio-drivers](https://github.com/rcore-os/virtio-drivers) | MIT；选择 MIT；[完整文本](../../tools/boot/licenses/virtio-drivers-0.13.0.txt) |
| volatile 0.4.6 | [volatile](https://github.com/rust-osdev/volatile) | MIT OR Apache-2.0；选择 MIT；[完整文本](../../tools/boot/licenses/volatile-0.4.6.txt) |
| x86_64 0.15.5 | [x86_64](https://github.com/rust-osdev/x86_64) | MIT/Apache-2.0；选择 MIT；[完整文本](../../tools/boot/licenses/x86_64-0.15.5.txt) |
| zerocopy 0.8.63 | [zerocopy](https://github.com/google/zerocopy) | BSD-2-Clause OR Apache-2.0 OR MIT；选择 MIT；[完整文本](../../tools/boot/licenses/zerocopy-0.8.63.txt) |
| zerocopy-derive 0.8.63 | [zerocopy-derive](https://github.com/google/zerocopy) | BSD-2-Clause OR Apache-2.0 OR MIT；选择 MIT；[完整文本](../../tools/boot/licenses/zerocopy-derive-0.8.63.txt) |

包体来自 crates.io 官方 registry，checksum 由 Cargo.lock 固定；精确包索引、原始 / 复制许可摘要保存在 evidence/t03-preflight-20261025-63e2193/。保留全部 22 包的 MIT 文本及 unicode-ident 的 Unicode 声明，共 23 份；为保守保留归属，构建阶段宏包的许可也随本地 ESP 的 /licenses/ 保存，不声称这些包全部链接进 guest。virtio-drivers 上游 LICENSE 缺末尾换行，本地仅补 LF；limine 沿用 T02 的相同处理，其余复制字节不变。完整 8 盘复核确认这些文件与正式源逐字相同。

本次未分发第三方源码、工具或镜像。原始许可文件不由摘要代替，未来发行仍需按最终链接 / 打包组成复核并确定原创许可。

T03 提交时两份 zerocopy 系列 MIT 文本仍与 registry 原文逐字相同。2026-11-09 主线 PR 预检按完整候选差异复现了文件末尾空行错误。两份仓库副本各删除一个末尾空行，保留末尾 LF、完整许可正文和署名。

## T04 已引入的 GPT 组件

2026-10-25 按授权新增下列 8 个精确 registry 包，保留既有 22 个包版本与摘要。gpt_disk_io 关闭默认 feature，不启用 std / alloc；纯存储契约可在宿主测试，硬件依赖仍仅用于裸机。Cargo.lock 固定包体 checksum，xtask 仍仅使用 std。

| 包 / 精确版本 | 官方来源 | 上游许可与本次保留 |
| --- | --- | --- |
| gpt_disk_io 0.17.0 | [gpt_disk_io](https://github.com/google/gpt-disk-rs)；[crate](https://crates.io/crates/gpt_disk_io/0.17.0) | MIT OR Apache-2.0；保留 MIT；[完整文本](../../tools/boot/licenses/gpt_disk_io-0.17.0.txt) |
| gpt_disk_types 0.16.1 | [gpt_disk_types](https://github.com/google/gpt-disk-rs)；[crate](https://crates.io/crates/gpt_disk_types/0.16.1) | MIT OR Apache-2.0；保留 MIT；[完整文本](../../tools/boot/licenses/gpt_disk_types-0.16.1.txt) |
| bytemuck 1.25.2 | [bytemuck](https://github.com/Lokathor/bytemuck)；[crate](https://crates.io/crates/bytemuck/1.25.2) | Zlib OR Apache-2.0 OR MIT；保留 MIT；[完整文本](../../tools/boot/licenses/bytemuck-1.25.2.txt) |
| bytemuck_derive 1.12.1 | [bytemuck_derive](https://github.com/Lokathor/bytemuck)；[crate](https://crates.io/crates/bytemuck_derive/1.12.1) | Zlib OR Apache-2.0 OR MIT；保留 MIT；[完整文本](../../tools/boot/licenses/bytemuck_derive-1.12.1.txt) |
| crc 3.4.0 | [crc](https://github.com/mrhooray/crc-rs.git)；[crate](https://crates.io/crates/crc/3.4.0) | MIT OR Apache-2.0；保留 MIT；[完整文本](../../tools/boot/licenses/crc-3.4.0.txt) |
| crc-catalog 2.5.0 | [crc-catalog](https://github.com/akhilles/crc-catalog.git)；[crate](https://crates.io/crates/crc-catalog/2.5.0) | MIT OR Apache-2.0；保留 MIT；[完整文本](../../tools/boot/licenses/crc-catalog-2.5.0.txt) |
| ucs2 0.3.3 | [ucs2](https://github.com/rust-osdev/ucs2-rs)；[crate](https://crates.io/crates/ucs2/0.3.3) | MPL-2.0；保留 MPL-2.0；[完整文本](../../tools/boot/licenses/ucs2-0.3.3.txt) |
| uguid 2.2.1 | [uguid](https://github.com/google/gpt-disk-rs)；[crate](https://crates.io/crates/uguid/2.2.1) | MIT OR Apache-2.0；保留 MIT；[完整文本](../../tools/boot/licenses/uguid-2.2.1.txt) |

上游源文件未修改、未整包复制入仓库；许可从经 Cargo 校验的原包复制，仅对缺末尾换行的文本补 LF，原始与复制摘要见 evidence/t04-preflight-20261025-a37b3ef/license-copies.json。全部 30 个外部包对应 31 份许可文本（含 Unicode 声明），随本地 ESP 保存。ucs2 是 MPL-2.0，不将其归为 MIT；未来对外分发需按实际制品履行其源码提供和告知义务。当前仍无对外分发，原创许可未定。

## T05 FAT 候选与来源

2026-10-25 用户确认后，仅新增 rust-fatfs 的 fatfs 0.4.0 Git 包，固定 commit `38b3a7950bf0e765e34286d1dfe76c519ee347e2`，并更新 Cargo.lock。来源为[上游固定提交](https://github.com/rafalh/rust-fatfs/tree/38b3a7950bf0e765e34286d1dfe76c519ee347e2)，包内声明 MIT；[完整许可文本](../../tools/boot/licenses/fatfs-0.4.0.txt)逐字复制，随本地 ESP 保存。无上游源码修改，无整包源码迁入正式源，无对外分发。

关闭默认 feature，仅启用 alloc / lfn / unicode；不启用 std、chrono 或默认日志等级。复用既有 bitflags 2.13.2 与 log 0.4.34，保留全部 30 个 registry 包版本和 checksum；合计 31 个外部包、32 份许可文本。no_std 使用库内 IO traits，无新增 core_io / byteorder。v0.3.6 的 no_std 路线涉及不同 IO 依赖，因此本批选用精确 commit，不跟随 master，也未宣称已验证 v0.3.6 的工具链兼容性。

来源、commit、feature 及原始 / 复制许可摘要保存于 `evidence/t05-preflight-20261025-4bacb57/fatfs-identity.json`；Cargo.lock 固定 Git 来源，真实编译 / 运行结果与候选冻结状态以[环境历史记录](../records/README.md)中的 T05 证据为准。Git commit 固定不等于对所有 FAT 用法的安全或兼容承诺；当前仅验证项目 DATA 接口及合成材料。

## T07 图形、输入与宿主依赖

2026-10-29 按已确认方案引入 embedded-graphics =0.8.2、pc-keyboard =0.9.0、embedded-graphics-simulator =0.8.0 和 serde_json =1.0.154。simulator 的事件封装把 Esc 转成 Quit 且不提供 FocusLost，用户另行批准把原闭包内 sdl2 =0.38.0 显式列为 host-runner 的可选直接依赖；使用原始 SDL 事件保留 Esc 清空与失焦 reset，不新增系统库或版本。

新增 46 个 registry 包（9 个内核构建闭包、37 个仅宿主闭包），包体合计 15349696 字节。原有 31 个外部包的版本、来源、checksum 与解析后的依赖关系保持不变。新包摘要由 Cargo.lock 固定，来源为 crates.io registry；精确声明、原始 / 复制许可摘要与闭包记录在 evidence/t07-runtime-20261029-e1b72f4/。没有整包源码迁入正式仓库、修改上游源码或对外分发。

内核两项直接依赖关闭默认 feature，保留 no_std；宿主 runner 默认关闭 SDL，gui 特性启用 simulator/with-sdl 和 sdl2；不启用 bundled 或 static-link。serde_json 仅用于宿主 xtask 的结构化 JSON 校验，T07 接入 QMP，T09 复用于串口命令结果；未进入内核依赖图，T09 无新增版本或依赖。xtask 自 T07 起不再是仅标准库。下表按最终锁列出新增包；构建辅助包不等同于 guest 运行链接组成。

| 包 / 精确版本 | 官方来源 | 范围 / 上游许可 / 本地文本 |
| --- | --- | --- |
| adler2 2.0.1 | [adler2](https://github.com/oyvindln/adler2) | 仅宿主；0BSD OR MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/adler2-2.0.1.txt) |
| aliasable 0.1.3 | [aliasable](https://github.com/avitex/rust-aliasable) | 仅宿主；MIT；[完整文本](../../tools/host/licenses/aliasable-0.1.3.txt) |
| autocfg 1.5.1 | [autocfg](https://github.com/cuviper/autocfg) | 内核闭包；Apache-2.0 OR MIT；[完整文本](../../tools/boot/licenses/autocfg-1.5.1.txt) |
| az 1.2.1 | [az](https://gitlab.com/tspiteri/az) | 内核闭包；MIT/Apache-2.0；[完整文本](../../tools/boot/licenses/az-1.2.1.txt) |
| base64 0.22.1 | [base64](https://github.com/marshallpierce/rust-base64) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/base64-0.22.1.txt) |
| bitflags 1.3.2 | [bitflags](https://github.com/bitflags/bitflags) | 仅宿主；MIT/Apache-2.0；[完整文本](../../tools/host/licenses/bitflags-1.3.2.txt) |
| byteorder 1.5.0 | [byteorder](https://github.com/BurntSushi/byteorder) | 内核闭包；Unlicense OR MIT；[完整文本](../../tools/boot/licenses/byteorder-1.5.0.txt) |
| byteorder-lite 0.1.0 | [byteorder-lite](https://github.com/image-rs/byteorder-lite) | 仅宿主；Unlicense OR MIT；[完整文本](../../tools/host/licenses/byteorder-lite-0.1.0.txt) |
| cfg-if 1.0.5 | [cfg-if](https://github.com/rust-lang/cfg-if) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/cfg-if-1.0.5.txt) |
| crc32fast 1.5.3 | [crc32fast](https://github.com/srijs/rust-crc32fast) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/crc32fast-1.5.3.txt) |
| embedded-graphics 0.8.2 | [embedded-graphics](https://github.com/embedded-graphics/embedded-graphics) | 内核闭包；MIT OR Apache-2.0；[完整文本](../../tools/boot/licenses/embedded-graphics-0.8.2.txt) |
| embedded-graphics-core 0.4.1 | [embedded-graphics-core](https://github.com/embedded-graphics/embedded-graphics) | 内核闭包；MIT OR Apache-2.0；[完整文本](../../tools/boot/licenses/embedded-graphics-core-0.4.1.txt) |
| embedded-graphics-simulator 0.8.0 | [embedded-graphics-simulator](https://github.com/embedded-graphics/simulator) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/embedded-graphics-simulator-0.8.0.txt) |
| fdeflate 0.3.7 | [fdeflate](https://github.com/image-rs/fdeflate) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/fdeflate-0.3.7.txt) |
| flate2 1.1.10 | [flate2](https://github.com/rust-lang/flate2-rs) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/flate2-1.1.10.txt) |
| float-cmp 0.9.0 | [float-cmp](https://github.com/mikedilger/float-cmp) | 内核闭包；MIT；[完整文本](../../tools/boot/licenses/float-cmp-0.9.0.txt) |
| heck 0.4.1 | [heck](https://github.com/withoutboats/heck) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/heck-0.4.1.txt) |
| image 0.25.10 | [image](https://github.com/image-rs/image) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/image-0.25.10.txt) |
| itoa 1.0.18 | [itoa](https://github.com/dtolnay/itoa) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/itoa-1.0.18.txt) |
| lazy_static 1.5.1 | [lazy_static](https://github.com/rust-lang-nursery/lazy-static.rs) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/lazy_static-1.5.1.txt) |
| libc 0.2.191 | [libc](https://github.com/rust-lang/libc) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/libc-0.2.191.txt) |
| memchr 2.8.3 | [memchr](https://github.com/BurntSushi/memchr) | 仅宿主；Unlicense OR MIT；[完整文本](../../tools/host/licenses/memchr-2.8.3.txt) |
| micromath 2.1.0 | [micromath](https://github.com/tarcieri/micromath) | 内核闭包；Apache-2.0 OR MIT；[完整文本](../../tools/boot/licenses/micromath-2.1.0.txt) |
| miniz_oxide 0.8.9 | [miniz_oxide](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide) | 仅宿主；MIT OR Zlib OR Apache-2.0；[完整文本](../../tools/host/licenses/miniz_oxide-0.8.9.txt) |
| miniz_oxide 0.9.1 | [miniz_oxide](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide) | 仅宿主；MIT OR Zlib OR Apache-2.0；[完整文本](../../tools/host/licenses/miniz_oxide-0.9.1.txt) |
| moxcms 0.8.1 | [moxcms](https://github.com/awxkee/moxcms.git) | 仅宿主；BSD-3-Clause OR Apache-2.0；[完整文本](../../tools/host/licenses/moxcms-0.8.1.txt) |
| num-traits 0.2.19 | [num-traits](https://github.com/rust-num/num-traits) | 内核闭包；MIT OR Apache-2.0；[完整文本](../../tools/boot/licenses/num-traits-0.2.19.txt) |
| ouroboros 0.18.5 | [ouroboros](https://github.com/someguynamedjosh/ouroboros) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/ouroboros-0.18.5.txt) |
| ouroboros_macro 0.18.5 | [ouroboros_macro](https://github.com/someguynamedjosh/ouroboros) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/ouroboros_macro-0.18.5.txt) |
| pc-keyboard 0.9.0 | [pc-keyboard](https://github.com/rust-embedded-community/pc-keyboard.git) | 内核闭包；MIT OR Apache-2.0；[完整文本](../../tools/boot/licenses/pc-keyboard-0.9.0.txt) |
| png 0.18.1 | [png](https://github.com/image-rs/image-png) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/png-0.18.1.txt) |
| proc-macro2-diagnostics 0.10.1 | [proc-macro2-diagnostics](https://github.com/SergioBenitez/proc-macro2-diagnostics) | 仅宿主；MIT/Apache-2.0；[完整文本](../../tools/host/licenses/proc-macro2-diagnostics-0.10.1.txt) |
| pxfm 0.1.30 | [pxfm](https://github.com/awxkee/pxfm) | 仅宿主；BSD-3-Clause OR Apache-2.0；[完整文本](../../tools/host/licenses/pxfm-0.1.30.txt) |
| sdl2 0.38.0 | [sdl2](https://github.com/Rust-SDL2/rust-sdl2) | 仅宿主；MIT；[完整文本](../../tools/host/licenses/sdl2-0.38.0.txt) |
| sdl2-sys 0.38.0 | [sdl2-sys](https://github.com/rust-sdl2/rust-sdl2) | 仅宿主；MIT AND Zlib；[完整文本](../../tools/host/licenses/sdl2-sys-0.38.0.txt) |
| serde 1.0.229 | [serde](https://github.com/serde-rs/serde) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/serde-1.0.229.txt) |
| serde_core 1.0.229 | [serde_core](https://github.com/serde-rs/serde) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/serde_core-1.0.229.txt) |
| serde_derive 1.0.229 | [serde_derive](https://github.com/serde-rs/serde) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/serde_derive-1.0.229.txt) |
| serde_json 1.0.154 | [serde_json](https://github.com/serde-rs/json) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/serde_json-1.0.154.txt) |
| simd-adler32 0.3.10 | [simd-adler32](https://github.com/mcountryman/simd-adler32) | 仅宿主；MIT；[完整文本](../../tools/host/licenses/simd-adler32-0.3.10.txt) |
| static_assertions 1.1.0 | [static_assertions](https://github.com/nvzqz/static-assertions-rs) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/static_assertions-1.1.0.txt) |
| version-compare 0.1.1 | [version-compare](https://gitlab.com/timvisee/version-compare) | 仅宿主；MIT；[完整文本](../../tools/host/licenses/version-compare-0.1.1.txt) |
| version_check 0.9.5 | [version_check](https://github.com/SergioBenitez/version_check) | 仅宿主；MIT/Apache-2.0；[完整文本](../../tools/host/licenses/version_check-0.9.5.txt) |
| yansi 1.0.1 | [yansi](https://github.com/SergioBenitez/yansi) | 仅宿主；MIT OR Apache-2.0；[完整文本](../../tools/host/licenses/yansi-1.0.1.txt) |
| zlib-rs 0.6.8 | [zlib-rs](https://github.com/trifectatechfoundation/zlib-rs) | 仅宿主；Zlib；[完整文本](../../tools/host/licenses/zlib-rs-0.6.8.txt) |
| zmij 1.0.23 | [zmij](https://github.com/dtolnay/zmij) | 仅宿主；MIT；[完整文本](../../tools/host/licenses/zmij-1.0.23.txt) |

对双许可包选择 MIT；其余按保留文本声明。sdl2-sys 的 MIT 来自同一固定上游 commit `52de59121c087d43b555f6d9e1aaae35a0cb0ed6` 的仓库根 LICENSE（与 sdl2 包一致），另保留[SDL Zlib 文本](../../tools/host/licenses/sdl2-sys-0.38.0-zlib.txt)；未编译包内 bundled SDL。embedded-graphics-core 的包体未带 LICENSE，从其 VCS 身份 `3b7458ff9e0e5201191366f442297ba49d1ff2c5` 的官方仓库取得 MIT 文本。缺末尾换行的许可补 LF；sdl2-sys 的 SDL Zlib 文本与 zlib-rs 文本的本地复制件另清除行尾空格以符合仓库文本检查，许可正文和署名不变，隔离缓存保留原件。提交前暂存检查另发现 ouroboros、ouroboros_macro、sdl2-sys 的 SDL Zlib 文本及 version-compare 复制件末尾多余空行，仅删除这些空行并保留一个末尾 LF；格式变化摘要另见 `evidence/disk-cleanup-20261029/license-format.json`。记录原始和复制摘要，不改检查规则。

字形使用 embedded-graphics 同包的 ASCII 6×10 / 10×20 字体，800×600 以上采用 10×20；保留 [fonts/src/README 与两份 BDF 声明](../../tools/boot/licenses/embedded-graphics-0.8.2-fonts.txt)，含 X.Org 来源、Markus Kuhn 注记与 public domain 声明，未下载独立字体。字体声明与 9 个新增内核许可进入本地 ESP；宿主依赖许可留 tools/host/licenses，不进入 guest。

宿主 GUI 动态复用已安装的 sdl2-compat 2.32.72 / SDL3 3.4.16，只设置本次子进程链接参数；固定安装收据、库路径与 SHA-256 记入 xtask 日志。官方来源为 [sdl2-compat](https://github.com/libsdl-org/sdl2-compat) 与 [SDL](https://github.com/libsdl-org/SDL)，均保留现有 keg 内的 Zlib 许可；本批不复制、打包或分发原生库，未安装 SDL2 Classic、CMake 或全局开发组件。实际可运行范围与未验证面由 current 指向的 T07 验收记录说明。

## T29 Linux Live 来源与许可

本地安装验收选用 [Alpine Linux 官网](https://alpinelinux.org/downloads/)提供的 [3.25.0 virt x86_64 ISO](https://dl-cdn.alpinelinux.org/alpine/v3.25/releases/x86_64/alpine-virt-3.25.0-x86_64.iso)。它已有适用于虚拟机的内核、VirtIO 驱动和部署所需的 BusyBox 工具，离线运行不需要软件仓库。按[官方 SHA-256](https://dl-cdn.alpinelinux.org/alpine/v3.25/releases/x86_64/alpine-virt-3.25.0-x86_64.iso.sha256)核对下载，ISO、内核、initramfs 三个摘要锁入[引导清单](../../tools/boot/manifest.tsv)。本次未做 OpenPGP 签名验证。

宿主仅提取 `boot/vmlinuz-virt` 和 `boot/initramfs-virt`，不修改上游原件。在原始 gzip 成员后按 [Linux initramfs 格式](https://www.kernel.org/doc/html/latest/driver-api/early-userspace/buffer-format.html)追加独立 newc 归档，内含项目的[部署脚本](../../tools/boot/live-init.sh)和本次源目标参数。ISO 的 EFI、modloop 和 APK 仓库不随该内存盘加载，Linux 组件不写入 RadishRoot 的 `system.img` 或安装目标。

**实际输入与上游标识。** 版本依据 ISO 内 `apks/x86_64/APKINDEX.tar.gz`、initramfs 文件、内核版本及 [Alpine v3.25.0 的 aports 配方](https://github.com/alpinelinux/aports/tree/v3.25.0/main)。表内许可按包来源记录，版本来自配方时仅用于定位对应源包，不能证明归档内每个文件均采用整个包的许可。

| 组件与来源 | 版本及用途 | 许可标识 |
| --- | --- | --- |
| [linux-virt](https://github.com/alpinelinux/aports/blob/v3.25.0/main/linux-lts/APKBUILD) | 7.3.7-r1，内核及模块，运行时版本 7.3.7-1-virt，载入 virtio_blk | [GPL-2.0-only](https://www.kernel.org/doc/html/latest/process/license-rules.html)，各文件保留自身声明 |
| [mkinitfs](https://github.com/alpinelinux/aports/blob/v3.25.0/main/mkinitfs/APKBUILD) | 3.15.0-r0，原 initramfs 与其中的 init 脚本。本轮用 rdinit 指定项目脚本 | GPL-2.0-only |
| [BusyBox](https://busybox.net/license.html)、musl | 1.38.0-r9、1.2.6-r7，shell、挂载伪文件系统、整盘校验、写入、刷新和关机 | GPL-2.0-only、MIT |
| [kmod](https://github.com/alpinelinux/aports/blob/v3.25.0/main/kmod/APKBUILD)、libcrypto3、zlib | 34.4-r0、3.5.10-r0、1.4-r0，模块装载及运行库 | GPL-2.0-or-later、Apache-2.0、Zlib |
| [zstd](https://github.com/alpinelinux/aports/blob/v3.25.0/main/zstd/APKBUILD)、[xz](https://github.com/alpinelinux/aports/blob/v3.25.0/main/xz/APKBUILD) | 1.6.0-r1、5.8.4-r0，libzstd、liblzma | BSD-3-Clause OR GPL-2.0-or-later；xz 源包列 GPL-2.0-or-later、0BSD、Public-Domain、LGPL-2.1-or-later |

原 initramfs 还包含未由部署脚本直接调用的组件。ISO 索引列出 apk-tools / libapk 3.0.11-r0（GPL-2.0-only）、libssl3 3.5.10-r0（Apache-2.0）、libblkid / libuuid 2.42.4-r3（分别为 LGPL-2.1-or-later、BSD-3-Clause）、libeconf 0.8.8-r0（MIT）。另按同标签配方登记 [cryptsetup](https://github.com/alpinelinux/aports/blob/v3.25.0/main/cryptsetup/APKBUILD) 2.8.8-r0（GPL-2.0-or-later WITH cryptsetup-OpenSSL-exception）、[lvm2](https://github.com/alpinelinux/aports/blob/v3.25.0/main/lvm2/APKBUILD) 2.03.44-r1（GPL-2.0-or-later、LGPL-2.1-or-later、BSD-2-Clause）及 [json-c](https://github.com/alpinelinux/aports/blob/v3.25.0/main/json-c/APKBUILD) 0.19-r1（MIT）的库来源。

本次仅作本地评估。ISO 缓存在忽略目录 `work/t29-live/`，提取物、追加归档与试验盘留在 `target/`，均未随仓库分发。组件与本地材料的对应关系见[T31 内部交付材料核对](#t31-内部交付材料核对)。此次核对未授予外发权限。[运行与证据](../records/acceptance/m5.md#267-t29-linux-live-安装与目标保护)

## T31 内部交付材料核对

本轮采用[产品规划](../product-plan.md)所述的本地研究、开发和内部评估方式。材料保留在项目所有者控制的检出、工具缓存和验收目录中。保留[原创许可](../../LICENSE)及完整归属文本。四文件包须连同源码检出与配套材料使用。没有向第三方提供镜像、安装介质、依赖镜像、托管服务或源码镜像。

| 实物 | 本地归属与核对方式 | 位置及边界 |
| --- | --- | --- |
| 原创源码、脚本、文档和系统内核 | 保留根 LICENSE、Git 提交、构建输入及内核读回摘要。原创许可只覆盖原创部分 | 源码检出与本地系统盘。ESP 的 `licenses/LICENSE` 属于 Limine，不能代替仓库根 LICENSE |
| 依赖与字体 | [Cargo.lock](../../Cargo.lock) 锁定 76 个 registry 包和一个 Git 版本。逐项来源与选择的许可见 T02–T07 各表。当前 40 份构建依赖主文本及 Unicode、字体两份补充声明来自 [boot/licenses](../../tools/boot/licenses/embedded-graphics-0.8.2-fonts.txt)，另有 37 份宿主主文本和一份 [SDL 声明](../../tools/host/licenses/sdl2-sys-0.38.0-zlib.txt) | 前 42 份与两份 Limine 声明随盘。后 38 份保留在检出中。目录归类只表示声明存放位置，包含构建期依赖，不推算所有 crate 均链接进内核 |
| EFI 与引导器 | [Limine 原归档](#t02-已引入的引导组件)的 EFI、LICENSE、3RDPARTY.md 分别核对，保留多项上游声明 | EFI 和两份原文由[制盘脚本](../../tools/boot/build-disk.sh)写入 ESP，并从成盘逐件读回 |
| Rust、Docker、Debian 制盘工具、QEMU、固件和可选 SDL 环境 | 复用既有[工具登记](#本地开发工具清单)、[固件说明](#本机-qemu-与随包固件)、[工具链归属](#本机-rust-nightly-工具链)和本机完整声明。制盘工具沿用[包清单](../../tools/debian-image/packages.tsv)及[快照配置](../../tools/debian-image/snapshot.sources) | 工具与固件供本机运行，VARS 副本留在运行目录。内核中来自 Rust 的运行库单独保留工具链版权材料，不能由 Cargo 包清单推导其再分发条件 |
| Alpine、Linux、BusyBox、模块及库 | ISO、原始内核与原始 initramfs 由[引导清单](../../tools/boot/manifest.tsv)锁定。逐件清点见[环境 §2.69](../records/acceptance/m5.md#269-t31-内部交付材料与复验报告)。上游包、配方、原始许可和例外见[T29 登记](#t29-linux-live-来源与许可) | 仅在宿主本地组装。安装时加载内存中的部署脚本，安装目标只接收系统镜像。归档中的未调用组件仍单独登记 |

[报告生成器](../../scripts/prepare-acceptance.py)生成 `third-party.tsv`，每行是一个声明文件的存放位置、文件名、摘要、来源与归档摘要或提交。对照仓库与原归档保留完整文本。补充声明和主文件分别校验。该索引只覆盖 ESP 与宿主许可目录、两份 Limine 声明；上表另列装配工具、固件、安装介质和原创内容。

**对外分发仍受阻。** 若改变交付对象或方式，先取得原创内容对应的书面授权，再以拟外发的每个文件为准复核版权与许可原文、例外、修改说明、对应源码、补丁、构建配置和取得方式。Linux 的系统调用例外及文件级标识见[内核许可规则](https://www.kernel.org/doc/html/latest/process/license-rules.html)，BusyBox 的对应源码及配置见[上游说明](https://busybox.net/license.html)。模块自报标识、配方链接与缓存摘要均不足以替代这项复核。本轮没有装配供外发的源码归档、固件包或 Live 介质，也没有得到发布许可。
