---
maintenance: living
---

# 存储、共享服务与电源

先核对[环境要求](../environment.md)、[授权与隔离](../../governance/agent-collaboration.md#系统与虚拟机操作)。以下命令按场景选用，启动数和时限用于估算，运行结论见[验收记录](../../records/README.md)。

## T05 FAT 持久化与独立读取入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --fat-only
```

`--fat-only` 复用完整 suite 中同一 T05 编排，生成 8 张引导 / 源盘与 6 张 DATA 副本，执行 7 次启动：写入、同盘只读重开、只读拒绝、文件目录项写回失败、卷 FSInfo 写回失败、最终设备 flush 失败、损坏 FAT 拒绝。单次仍为 60 秒上限；不得与其他 VM 分组同时使用，分组成功不代表整套 `test --vm` 通过。默认 `run --serial` 完成 T04 只读探测后，由 T08 服务只读查询 DATA，再进入 T06 / T07 循环；自动写入验收仅由 boot-test 白名单调用。

DATA 挂载只经 GPT 验证的 Partition；字节流每次最多操作一个扇区内的字节，不增加缓存。首次 IO 错误锁存并拒绝后续设备访问，避免 File / FileSystem 的 Drop 自动重试隐藏错误。每次挂载最多 100000 次流操作（含 seek），用完明确失败，这是防止异常遍历的次数边界，不是实时超时或未来文件服务的长期配额。成功顺序为文件显式 flush、释放目录句柄、卷 flush、显式 unmount、最终设备 flush；只读挂载无脏写入，流 flush 是无写入动作且不会发设备请求。具体名称限制见 [T05 实施契约](../../topics/storage-files.md#t05-本批实施契约)。

预置材料由 mtools 写入本次副本；guest 写入后，宿主先结束并 wait QEMU，再通过 `tools/boot/check-fat.sh` 调用固定 mtools / dosfstools。磁盘以只读 bind 挂入无网络工具容器，`mdir -b -s` 核对精确名称，`mcopy` 提取到 ASCII 案例文件名，避免宿主路径规范化混淆 `é` 与 `e` + combining acute；比较长度、字节、SHA-256，分区副本仅运行 `fsck.fat -n`。原磁盘不挂载写入、不修复；DATA 外字节与源盘逐块比较。工具容器限制 1 CPU / 256 MiB / 64 PID，结束按唯一名称回收。

文件 / 卷写回失败是流入口的显式单次写失败注入，后续尝试由首错锁存拒绝；最终 flush 失败将该次 VirtIO 请求类型改为 unsupported，核对真实设备负响应及 Flush 阶段。两者不冒充物理设备损坏。失败副本仍独立观察，记录零长文件、未引用簇、脏标记或过期 FSInfo；文件可读不能推翻先前失败，也不能宣称持久化已确认。无正常关机、重启命令或断电事务保证。

## T08 类型化文件服务入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --service-only
```

`--service-only` 与其他 VM 分组互斥，复用完整套件中的七例：创建、同盘只读重开、只读拒绝、FileSync / VolumeSync / DeviceFlush 失败及损坏 FAT。生成 8 张引导 / 源盘和 6 张数据副本；单次 VM 限 60 秒。只验证此组不代表完整基础套件通过。实际结果和范围见[验收记录 §2.20](../../records/acceptance/m1.md#220-t08-共享文件服务验收)。

生产入口为 `kernel::services::FileService`，真实后端为 `FatBackend`；`Request` / `Reply` 提供 list、分页 read 与 create-text。操作记录、错误、部分副作用、变更事件、启动 / 卷 / 代次绑定的引用均由同一服务生成。路径、上限和失败契约见 [T08](../../topics/storage-files.md#t08-实施契约与验证方案)。宿主替身仅在 cfg(test) 下存在。100000 次 Stream 调用预算可能先于满卷遍历结束，此时明确报 ResourceLimit / Budget 并离线，不能据此声称 NoSpace。

每次启动由 xtask 从 OS 随机源生成 16 字节非零身份，以 QEMU `fw_cfg` 只读项提供并保留 `boot-id.bin`；当前仅支持固定 q35 平台，身份缺失或非法即失败。默认 T04 探测后将仍活动的唯一 Driver 交给服务，输出 `LIVE owner=file-service`；独立存储用例仍执行设备停止 / DMA 释放核对。服务先读 DATA 根目录并保留实例，随后进入原有图形循环；T09 串口控制台共用该服务；图形终端和文件列表由 T10 复用该服务。

真实写入只有 file flush、volume flush、unmount 和最终设备 flush 全部成功才发布成功。服务失败注入在适配器入口执行一次写 / flush 拒绝，日志标注 `adapter-once`；这与 T05 最终 flush 的真实设备 unsupported 响应不同，不混称物理设备故障。首错后封锁后续 IO，记录创建、已确认负载字节和可能修改，并让服务离线；不删除半成品。mtools / dosfstools 与独立 Python GPT / FAT 读取在 guest 退出后检查内容、只读不变和 DATA 外不变；失败盘中的可读内容不代表持久化已确认。

## T12 正常同步与电源入口

```sh
env CARGO_HOME="$PWD/work/cargo-home" RUSTUP_AUTO_INSTALL=0 cargo +nightly-2026-10-13 xtask test --vm --power-only
```

`--power-cases CASE,...` 只从同一七例白名单选择，拒绝未知 / 重复名称并复用相同编排；结果明确标为子集。`--power-only` 与其他分组互斥，复用完整套件的七类场景、8 次 QEMU 进程：显式 sync 后继续写入、正常 shutdown、guest reset 后同盘读回并 shutdown、VolumeSync / DeviceFlush 失败、平台拒绝及只读同步。生成 9 张引导 / 源盘和 7 张 DATA 副本，均为 1 GiB 稀疏普通文件，单进程最多 60 秒。失败例由宿主停止，成功例必须由 guest 请求自然退出；受控 reboot 的两个进程分别记账。不据此宣称完整基础、 AT14、安装或 M1 通过。

Shell 命令表是九命令的唯一来源，`sync` / `reboot` / `shutdown` 不接受参数；图形和串口经同一 FileService 请求。单 BSP 独占服务先停写 / Drain，再挂载并同步卷、显式 unmount、取得真实设备 flush 响应；没有跨请求文件句柄或异步写缓存。只读 sync 也真实 flush 设备，不写扇区。成功 sync 恢复写入，电源准备后继续停写；后续修改明确 ShuttingDown，同步本身不发布文件 ChangeEvent。操作记录在电源状态存续期间保留，诊断请求仍按有限容量淘汰其他记录。

电源准备输出为 `power-prepared` / `power_completed=false`，不表示关机已经成功。共享工作台显示 live power 状态及原始错误，终端历史保持准备时快照；explain 查询同一原操作的后续阶段。平台确认固定 FADT / ICH9 端口后，经 Quiesce 确认设备 reset=0、关闭 bus master、回收 DMA，再记录 Requested 并执行一次寄存器请求；寄存器请求后仍运行超过 500 ms 时转为 PowerNotTaken，保留诊断界面。同步、设备停止或平台失败阻断正常电源，没有自动重试或强制关机入口。

`RR:T12:PREPARED` / `STOP` / `REQUEST` 分别记录真实同步边界、设备安全停止和平台请求；独立校验要求顺序及操作 ID 一致。QMP 必须提供 guest=true 且 reason 精确匹配的 SHUTDOWN 事件，进程须自然退出为 0；缺失、重复、host 请求或错误原因均失败。保留 `-no-reboot` 将 guest reset 变为可观察退出，然后编排自动重新打开同一 DATA 副本，以 OS 随机源发放新 boot_id；这是两个进程的受控重启链，不是同进程连续重启。新 boot_id 不依赖时钟或原镜像固定身份。

`--power-only` / `--power-cases` 验证专用电源路径，T13 的 [`demo`](workbench.md#t13-m1-自动演示入口) 复用自然退出识别和同盘重开。`run --serial` 在首帧 / 静止检查后由宿主结束，`run --gui` 在短交互 / 静止检查后由宿主结束。完整 Cocoa 演示使用 [`demo --gui`](workbench.md#t13-cocoa-人工演示入口与清单)。宿主 `ui --host --disk` 只共用只读服务与视图。

失败注入仅限 boot-test：卷 / flush 在既有同步适配器明确单次失败，平台例明确拒绝能力，不冒充物理故障。所有盘在 guest 退出后以独立 mtools / dosfstools 只读核对精确路径 / 字节 / 结构及 DATA 外不变；可写场景不宣称宿主像素回放。真实验收结果、候选和资源以 current 指向的报告为准。
