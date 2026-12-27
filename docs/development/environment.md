---
maintenance: living
---

# 开发环境清单与安装候选

本页维护项目锁定的环境要求。当前机器的可用性须按本次任务读取，旧安装收据与历史运行记录不能代替预检。先查[当前状态](../status/current.md)，再按[内部候选交接](delivery.md)准备已有输入。

## 开发与验收环境

| 组件 | 核对依据和边界 |
| --- | --- |
| Rust | [工具链](../../rust-toolchain.toml)指定 nightly-2026-10-13、rust-src、rustfmt、clippy 与 `x86_64-unknown-none`。显式选择 nightly，禁止自动安装。依赖按 [Cargo.lock](../../Cargo.lock) 锁定，本地命令沿用离线缓存 |
| 宿主与工具 | 日常使用 macOS arm64。仓库检查需要 Python 3.10+，交接生成器和 CI 辅助需要 3.11+。Git、shasum、进程组管理、bsdtar、Cocoa 和可选 SDL 按实际任务核对 |
| 固定来宾 | [工具清单](../../tools/boot/manifest.tsv)锁定 QEMU 11.1.2、pc-q35-11.1、TCG、1 vCPU、512 MiB。OVMF code 只读，变量模板每轮独立复制，使用匹配固件和 Limine 12.9.4，来宾关闭网络 |
| 制盘与复核 | 锁定的 Debian ARM64 工具镜像，[构建配方](../../tools/debian-image/Dockerfile)与[包版本](../../tools/debian-image/packages.tsv)。只对任务专用 1 GiB 虚拟盘操作。独立读取前确认 guest 退出 |
| 安装 | [Alpine Live 来源与许可](../governance/licensing-and-sources.md#t29-linux-live-来源与许可)。核对原始 ISO 摘要及只读源，目标由工具独占新建。安装、启动、关机和重启各自取证 |

## 验证与变更

1. 核对当前 Git 身份和差异、锁定版本、输入位置、摘要及本轮资源范围。缺少依赖和工具时记录缺项，安装与下载需另行授权。
2. 依次区分宿主检查、裸机链接、模拟界面、真实 QEMU、独立读盘和安装证据。按[验证入口](standards.md#4-构建入口与检查)选择对应操作手册。
3. 改变环境基线时同步工具清单、调用方和[许可登记](../governance/licensing-and-sources.md)。新增实测写入[对应阶段记录](../records/README.md)，保留失败证据与[原件索引](../records/evidence.md)。

## 历史章节索引

旧报告仍可按原锚点跳转。下列章节的版本和权限仅适用于当次记录。

<a id="1-本机实测"></a>

- [1. 本机实测](../records/environment/setup.md#1-本机实测)

<a id="2-精确候选与已验证工具环境"></a>

- [2. 精确候选与已验证工具环境](../records/environment/setup.md#2-精确候选与已验证工具环境)

<a id="21-debian-registry-映射与工具包影响"></a>

- [2.1 Debian registry 映射与工具包影响](../records/environment/setup.md#21-debian-registry-映射与工具包影响)

<a id="快照签名与索引证据"></a>

- [快照签名与索引证据](../records/environment/setup.md#快照签名与索引证据)

<a id="22-正常-homebrew-qemu-安装基线与预演"></a>

- [2.2 正常 Homebrew QEMU 安装基线与预演](../records/environment/setup.md#22-正常-homebrew-qemu-安装基线与预演)

<a id="23-共享依赖与其他项目影响"></a>

- [2.3 共享依赖与其他项目影响](../records/environment/setup.md#23-共享依赖与其他项目影响)

<a id="24-正常-homebrew-安装与失败处理方案"></a>

- [2.4 正常 Homebrew 安装与失败处理方案](../records/environment/setup.md#24-正常-homebrew-安装与失败处理方案)

<a id="25-debian-apt--sqv-验证方法与实测"></a>

- [2.5 Debian apt / sqv 验证方法与实测](../records/environment/setup.md#25-debian-apt--sqv-验证方法与实测)

<a id="2026-10-14-实测结果"></a>

- [2026-10-14 实测结果](../records/environment/setup.md#2026-10-14-实测结果)

<a id="26-本地-debian-工具镜像构建与验收"></a>

- [2.6 本地 Debian 工具镜像：构建与验收](../records/environment/setup.md#26-本地-debian-工具镜像构建与验收)

<a id="27-gptfat-普通文件操作与独立读回"></a>

- [2.7 GPT/FAT 普通文件操作与独立读回](../records/environment/setup.md#27-gptfat-普通文件操作与独立读回)

<a id="28-qemu-正常安装后的实测核验"></a>

- [2.8 QEMU 正常安装后的实测核验](../records/environment/setup.md#28-qemu-正常安装后的实测核验)

<a id="29-rust-nightly-安装后工具核验"></a>

- [2.9 Rust nightly 安装后工具核验](../records/environment/setup.md#29-rust-nightly-安装后工具核验)

<a id="210-t01-工作区与真实链接验证"></a>

- [2.10 T01 工作区与真实链接验证](../records/acceptance/m0.md#210-t01-工作区与真实链接验证)

<a id="211-t02-引导与失败验收"></a>

- [2.11 T02 引导与失败验收](../records/acceptance/m0.md#211-t02-引导与失败验收)

<a id="212-t03-内存pci-与-dma-边界验收"></a>

- [2.12 T03 内存、PCI 与 DMA 边界验收](../records/acceptance/m0.md#212-t03-内存pci-与-dma-边界验收)

<a id="213-t04-块存储与-gpt-验收"></a>

- [2.13 T04 块存储与 GPT 验收](../records/acceptance/m0.md#213-t04-块存储与-gpt-验收)

<a id="214-t05-fat-持久化与独立读盘验收"></a>

- [2.14 T05 FAT 持久化与独立读盘验收](../records/acceptance/m0.md#214-t05-fat-持久化与独立读盘验收)

<a id="215-m0-收口证据核对"></a>

- [2.15 M0 收口证据核对](../records/acceptance/m0.md#215-m0-收口证据核对)

<a id="216-m0-干净候选补验与本地收口"></a>

- [2.16 M0 干净候选补验与本地收口](../records/acceptance/m0.md#216-m0-干净候选补验与本地收口)

<a id="217-t06-异常时钟与事件循环验收"></a>

- [2.17 T06 异常、时钟与事件循环验收](../records/acceptance/m1.md#217-t06-异常时钟与事件循环验收)

<a id="218-t07-图形输入与窗口验收"></a>

- [2.18 T07 图形、输入与窗口验收](../records/acceptance/m1.md#218-t07-图形输入与窗口验收)

<a id="219-旧测试盘清理"></a>

- [2.19 旧测试盘清理](../records/acceptance/m1.md#219-旧测试盘清理)

<a id="220-t08-共享文件服务验收"></a>

- [2.20 T08 共享文件服务验收](../records/acceptance/m1.md#220-t08-共享文件服务验收)

<a id="221-t09-最小终端与操作记录验收"></a>

- [2.21 T09 最小终端与操作记录验收](../records/acceptance/m1.md#221-t09-最小终端与操作记录验收)

<a id="222-t10-双面板工作台验收"></a>

- [2.22 T10 双面板工作台验收](../records/acceptance/m1.md#222-t10-双面板工作台验收)

<a id="223-t11-自动刷新与操作联动验收"></a>

- [2.23 T11 自动刷新与操作联动验收](../records/acceptance/m1.md#223-t11-自动刷新与操作联动验收)

<a id="224-t12-正常同步与电源验收"></a>

- [2.24 T12 正常同步与电源验收](../records/acceptance/m1.md#224-t12-正常同步与电源验收)

<a id="225-t13-m1-自动演示首轮验收"></a>

- [2.25 T13 M1 自动演示首轮验收](../records/acceptance/m1.md#225-t13-m1-自动演示首轮验收)

<a id="226-t13-cocoa-人工演示首窗部分证据"></a>

- [2.26 T13 Cocoa 人工演示首窗部分证据](../records/acceptance/m1.md#226-t13-cocoa-人工演示首窗部分证据)

<a id="227-t13-cocoa-两窗复验与鼠标证据缺口"></a>

- [2.27 T13 Cocoa 两窗复验与鼠标证据缺口](../records/acceptance/m1.md#227-t13-cocoa-两窗复验与鼠标证据缺口)

<a id="228-t13-cocoa-按窗口职责验收"></a>

- [2.28 T13 Cocoa 按窗口职责验收](../records/acceptance/m1.md#228-t13-cocoa-按窗口职责验收)

<a id="229-t13-at06-宿主与串口-guest-等价"></a>

- [2.29 T13 AT06 宿主与串口 guest 等价](../records/acceptance/m1.md#229-t13-at06-宿主与串口-guest-等价)

<a id="230-t13-at06-图形终端补验"></a>

- [2.30 T13 AT06 图形终端补验](../records/acceptance/m1.md#230-t13-at06-图形终端补验)

<a id="231-t13-at07-工作台交互验收"></a>

- [2.31 T13 AT07 工作台交互验收](../records/acceptance/m1.md#231-t13-at07-工作台交互验收)

<a id="232-t13-m1-空闲输入与内存测量"></a>

- [2.32 T13 M1 空闲输入与内存测量](../records/acceptance/m1.md#232-t13-m1-空闲输入与内存测量)

<a id="233-m1-内部预览候选核对"></a>

- [2.33 M1 内部预览候选核对](../records/acceptance/m1.md#233-m1-内部预览候选核对)

<a id="234-m1-候选无窗口复验与空间盘点"></a>

- [2.34 M1 候选无窗口复验与空间盘点](../records/acceptance/m1.md#234-m1-候选无窗口复验与空间盘点)

<a id="235-m1-候选-cocoa-预填复验"></a>

- [2.35 M1 候选 Cocoa 预填复验](../records/acceptance/m1.md#235-m1-候选-cocoa-预填复验)

<a id="236-t14-目录工作流实际验收"></a>

- [2.36 T14 目录工作流实际验收](../records/acceptance/m2.md#236-t14-目录工作流实际验收)

<a id="237-t15-复制重命名与覆盖实际验收"></a>

- [2.37 T15 复制、重命名与覆盖实际验收](../records/acceptance/m2.md#237-t15-复制重命名与覆盖实际验收)

<a id="238-t16-预览与分页实际验收"></a>

- [2.38 T16 预览与分页实际验收](../records/acceptance/m2.md#238-t16-预览与分页实际验收)

<a id="239-t17-输入历史表格与堆峰值实际验收"></a>

- [2.39 T17 输入历史、表格与堆峰值实际验收](../records/acceptance/m2.md#239-t17-输入历史表格与堆峰值实际验收)

<a id="240-t18-结果定位与同盘重启实际验收"></a>

- [2.40 T18 结果定位与同盘重启实际验收](../records/acceptance/m2.md#240-t18-结果定位与同盘重启实际验收)

<a id="241-t19-查询管道实际验收"></a>

- [2.41 T19 查询管道实际验收](../records/acceptance/m3.md#241-t19-查询管道实际验收)

<a id="242-t20-系统状态与对象实际验收"></a>

- [2.42 T20 系统状态与对象实际验收](../records/acceptance/m3.md#242-t20-系统状态与对象实际验收)

<a id="243-t21-写入失败与部分修改实际验收"></a>

- [2.43 T21 写入失败与部分修改实际验收](../records/acceptance/m3.md#243-t21-写入失败与部分修改实际验收)

<a id="244-t22-事件缺口与操作记录实际验收"></a>

- [2.44 T22 事件缺口与操作记录实际验收](../records/acceptance/m3.md#244-t22-事件缺口与操作记录实际验收)

<a id="245-t23-块请求超时与-dma-实际验收"></a>

- [2.45 T23 块请求超时与 DMA 实际验收](../records/acceptance/m3.md#245-t23-块请求超时与-dma-实际验收)

<a id="246-t23-复制协作与双端查询实际验收"></a>

- [2.46 T23 复制协作与双端查询实际验收](../records/acceptance/m3.md#246-t23-复制协作与双端查询实际验收)

<a id="247-t23-gpt--fat-故障查询实际验收"></a>

- [2.47 T23 GPT / FAT 故障查询实际验收](../records/acceptance/m3.md#247-t23-gpt--fat-故障查询实际验收)

<a id="248-t24-首批主路径重放与单字节反例"></a>

- [2.48 T24 首批主路径重放与单字节反例](../records/acceptance/m4.md#248-t24-首批主路径重放与单字节反例)

<a id="249-t24-at06-图形终端重放"></a>

- [2.49 T24 AT06 图形终端重放](../records/acceptance/m4.md#249-t24-at06-图形终端重放)

<a id="250-t24-双会话行编辑与历史重放"></a>

- [2.50 T24 双会话行编辑与历史重放](../records/acceptance/m4.md#250-t24-双会话行编辑与历史重放)

<a id="251-t25-at18-空闲与复制期输入响应"></a>

- [2.51 T25 AT18 空闲与复制期输入响应](../records/acceptance/m4.md#251-t25-at18-空闲与复制期输入响应)

<a id="252-t25-at17-复制删除循环与资源压力"></a>

- [2.52 T25 AT17 复制删除循环与资源压力](../records/acceptance/m4.md#252-t25-at17-复制删除循环与资源压力)

<a id="253-t25-at21-同盘关机与隔离中断"></a>

- [2.53 T25 AT21 同盘关机与隔离中断](../records/acceptance/m4.md#253-t25-at21-同盘关机与隔离中断)

<a id="254-t26-at04-运行时故障与非法输入复验"></a>

- [2.54 T26 AT04 运行时故障与非法输入复验](../records/acceptance/m4.md#254-t26-at04-运行时故障与非法输入复验)

<a id="255-t26-at07-工作台交互与控件缺口"></a>

- [2.55 T26 AT07 工作台交互与控件缺口](../records/acceptance/m4.md#255-t26-at07-工作台交互与控件缺口)

<a id="256-t26-at07-文件列表滚动条"></a>

- [2.56 T26 AT07 文件列表滚动条](../records/acceptance/m4.md#256-t26-at07-文件列表滚动条)

<a id="257-t26-at07-复制图形进度条"></a>

- [2.57 T26 AT07 复制图形进度条](../records/acceptance/m4.md#257-t26-at07-复制图形进度条)

<a id="258-t26-at11-容量边界复验"></a>

- [2.58 T26 AT11 容量边界复验](../records/acceptance/m4.md#258-t26-at11-容量边界复验)

<a id="259-t26-存储拒绝与故障复验"></a>

- [2.59 T26 存储拒绝与故障复验](../records/acceptance/m4.md#259-t26-存储拒绝与故障复验)

<a id="260-t26-at16-块请求超时与-dma-隔离复验"></a>

- [2.60 T26 AT16 块请求超时与 DMA 隔离复验](../records/acceptance/m4.md#260-t26-at16-块请求超时与-dma-隔离复验)

<a id="261-t26-at17-资源循环与压力复验"></a>

- [2.61 T26 AT17 资源循环与压力复验](../records/acceptance/m4.md#261-t26-at17-资源循环与压力复验)

<a id="262-t26-at18-空闲与复制期输入响应复验"></a>

- [2.62 T26 AT18 空闲与复制期输入响应复验](../records/acceptance/m4.md#262-t26-at18-空闲与复制期输入响应复验)

<a id="263-t26-at22-目录联动与旧引用复验"></a>

- [2.63 T26 AT22 目录联动与旧引用复验](../records/acceptance/m4.md#263-t26-at22-目录联动与旧引用复验)

<a id="264-t26-at24-系统状态与操作详情复验"></a>

- [2.64 T26 AT24 系统状态与操作详情复验](../records/acceptance/m4.md#264-t26-at24-系统状态与操作详情复验)

<a id="265-t27-开发镜像候选与覆盖审查"></a>

- [2.65 T27 开发镜像候选与覆盖审查](../records/acceptance/m4.md#265-t27-开发镜像候选与覆盖审查)

<a id="266-t28-发行镜像与单盘启动验收"></a>

- [2.66 T28 发行镜像与单盘启动验收](../records/acceptance/m5.md#266-t28-发行镜像与单盘启动验收)

<a id="267-t29-linux-live-安装与目标保护"></a>

- [2.67 T29 Linux Live 安装与目标保护](../records/acceptance/m5.md#267-t29-linux-live-安装与目标保护)

<a id="268-t30-安装失败与独立启动验收"></a>

- [2.68 T30 安装失败与独立启动验收](../records/acceptance/m5.md#268-t30-安装失败与独立启动验收)

<a id="269-t31-内部交付材料与复验报告"></a>

- [2.69 T31 内部交付材料与复验报告](../records/acceptance/m5.md#269-t31-内部交付材料与复验报告)

<a id="270-t32-安装后-at21-入口预验"></a>

- [2.70 T32 安装后 AT21 入口预验](../records/acceptance/m5.md#270-t32-安装后-at21-入口预验)

<a id="271-t32-同候选自动复验"></a>

- [2.71 T32 同候选自动复验](../records/acceptance/m5.md#271-t32-同候选自动复验)

<a id="272-t32-cocoa-两窗实体键鼠复验"></a>

- [2.72 T32 Cocoa 两窗实体键鼠复验](../records/acceptance/m5.md#272-t32-cocoa-两窗实体键鼠复验)

<a id="273-t32-当前提交候选自动复核与交接刷新"></a>

- [2.73 T32 当前提交候选自动复核与交接刷新](../records/acceptance/m5.md#273-t32-当前提交候选自动复核与交接刷新)

<a id="274-t32-当前候选交接包刷新"></a>

- [2.74 T32 当前候选交接包刷新](../records/acceptance/m5.md#274-t32-当前候选交接包刷新)

<a id="275-t32-当前候选-cocoa-原生窗口复验续做"></a>

- [2.75 T32 当前候选 Cocoa 原生窗口复验续做](../records/acceptance/m5.md#275-t32-当前候选-cocoa-原生窗口复验续做)

<a id="276-t32-当前候选最终交付审查"></a>

- [2.76 T32 当前候选最终交付审查](../records/acceptance/m5.md#276-t32-当前候选最终交付审查)

<a id="277-候选-a-a1-诊断导出主路径真实复核"></a>

- [2.77 候选 A A1 诊断导出主路径真实复核](../records/acceptance/candidate-a.md#277-候选-a-a1-诊断导出主路径真实复核)

<a id="278-候选-a-a1-诊断导出失败矩阵真实复核"></a>

- [2.78 候选 A A1 诊断导出失败矩阵真实复核](../records/acceptance/candidate-a.md#278-候选-a-a1-诊断导出失败矩阵真实复核)

<a id="279-候选-a-a1-受控工作流观察"></a>

- [2.79 候选 A A1 受控工作流观察](../records/acceptance/candidate-a.md#279-候选-a-a1-受控工作流观察)

<a id="280-候选-a-a2-工作台动作入口与前置拒绝复验"></a>

- [2.80 候选 A A2 工作台动作入口与前置拒绝复验](../records/acceptance/candidate-a.md#280-候选-a-a2-工作台动作入口与前置拒绝复验)

<a id="3-安装影响与清理边界"></a>

- [3. 安装影响与清理边界](../records/environment/setup.md#3-安装影响与清理边界)

<a id="4-分层验证方案"></a>

- [4. 分层验证方案](../records/environment/setup.md#4-分层验证方案)

<a id="5-盘点限制与复核入口"></a>

- [5. 盘点限制与复核入口](../records/environment/setup.md#5-盘点限制与复核入口)
