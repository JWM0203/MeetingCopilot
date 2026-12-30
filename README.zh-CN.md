<div align="center">

# MeetingCopilot

**Windows / macOS 实时会议与面试助手**

实时转录对方说话 · 第一人称提词式回答 · 采集保护

<a href="https://github.com/JWM0203/MeetingCopilot/stargazers"><img src="https://img.shields.io/github/stars/JWM0203/MeetingCopilot?style=flat-square&logo=github&color=2a6df4" alt="GitHub stars"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache%202.0-3da639?style=flat-square" alt="license"></a>
<a href="https://github.com/JWM0203/MeetingCopilot"><img src="https://img.shields.io/badge/GitHub-仓库-181717?style=flat-square&logo=github" alt="GitHub 仓库"></a>
<a href="https://gitee.com/jwm0302/MeetingCopilot"><img src="https://img.shields.io/badge/Gitee-国内镜像-C71D23?style=flat-square&logo=gitee" alt="Gitee 国内镜像"></a>
<a href="https://xhslink.com/o/8Go8euGvpQv"><img src="https://img.shields.io/badge/小红书-视频效果-ff2442?style=flat-square&logo=xiaohongshu&logoColor=white" alt="小红书视频效果"></a>
<a href="https://www.xiaohongshu.com/discovery/item/6a50ddc800000000080027a6?source=webshare&xhsshare=pc_web&xsec_token=YBsteWYkixo34xXwfYeNXKL1SFbiOeg7mxQAZyq7wQIc4=&xsec_source=pc_share"><img src="https://img.shields.io/badge/小红书-开源推文-ff2442?style=flat-square&logo=xiaohongshu&logoColor=white" alt="小红书开源推文"></a>

[English](README.md) · [安装包](#选择安装包) · [手机遥控](#手机遥控) · [架构与性能](#架构与性能) · [命令行部署](#从源码部署原生版) · [快捷键](#直接按键设置快捷键) · [macOS](#macos-原生版) · [Windows](#windows-原生版) · [旧版下载](#下载) · [协议](#协议)

</div>

## 原生桌面版 0.3.2（正式版）

　　手机扫码即可[用浏览器收音和看字幕](#手机遥控)。在电脑左栏看转写和翻译，点一句发言，右栏给出回答建议。Windows 与 macOS 共用 Rust 界面，云端识别无需安装 Electron、浏览器内核或 Python。
　　0.3.2 修复旧版 macOS Core Audio 启动兼容问题，新增右上角爱心支持作者与离线付款二维码，以及可选 Beta 更新提醒（默认仅提醒正式版，需手动下载更新）。所有原生安装包仍是同一轻量版，无需另选完整版。

[![下载 48 秒中文产品演示，查看电脑和手机上的双语字幕与回答建议](docs/media/film-0.3.0-zh-CN.jpg)](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-0.3.0-zh-CN.mp4)

[中文演示 · 48 秒 · MP4 · 46.1 MB](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-0.3.0-zh-CN.mp4) · [English demo](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-0.3.0-en.mp4) · [桌面实机截图](docs/windows/native/meeting.png)

*以下为 0.3.0 历史演示与截图，视频使用模拟会议。片中二维码分别打开使用指南和项目主页，连接自己的电脑请扫软件里生成的码。*

### 选择安装包

[0.3.2 发布说明](https://github.com/JWM0203/MeetingCopilot/releases/tag/native-v0.3.2) · [SHA-256 校验清单](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/SHA256SUMS.txt) · [旧版 Electron 下载](#下载)

历史版本：[0.3.0 正式版](https://github.com/JWM0203/MeetingCopilot/releases/tag/native-v0.3.0) · [0.3.1 预发布版](https://github.com/JWM0203/MeetingCopilot/releases/tag/native-v0.3.1)

| 电脑 | 下载 | 选择与安装 |
| --- | --- | --- |
| Windows x64 | [安装版 EXE](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/MeetingCopilot-Native-0.3.2-win-x64-setup.exe) · 4.42 MiB | 自动在桌面和开始菜单创建带应用图标的快捷方式。重新运行安装包即可恢复。 |
| Windows x64 | [便携版 ZIP](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/MeetingCopilot-Native-0.3.2-win-x64.zip) · 5.87 MiB | 解压后运行 `MeetingCopilot.exe`，保留相邻文件 |
| Apple 芯片 Mac（M 系列） | **[安装版 DMG](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/MeetingCopilot-Native-0.3.2-macos-arm64.dmg)** · 7.05 MiB · [ZIP](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/MeetingCopilot-Native-0.3.2-macos-arm64.zip) · 6.14 MiB | 「关于本机」显示 Apple M 系列芯片，选 arm64 |
| Intel Mac | **[安装版 DMG](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/MeetingCopilot-Native-0.3.2-macos-x64.dmg)** · 7.24 MiB · [ZIP](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.2/MeetingCopilot-Native-0.3.2-macos-x64.zip) · 6.32 MiB | 「关于本机」显示 Intel 处理器，选 x64 |

　　**Mac 安装（macOS 14.2 及以上）**　打开 DMG，将 MeetingCopilot 拖入「应用程序」，推出磁盘映像后从「应用程序」启动。使用 ZIP 时，先解压再将 `MeetingCopilot.app` 拖入「应用程序」。
　　0.3.2 的候选包在 macOS 15 的 [Apple 芯片](https://github.com/JWM0203/MeetingCopilot/actions/runs/52729752459/job/163205468046)和 [Intel](https://github.com/JWM0203/MeetingCopilot/actions/runs/52729752459/job/163195989476)环境分别通过 DMG 挂载、复制、架构、签名及 52 帧离线演示校验；[Windows](https://github.com/JWM0203/MeetingCopilot/actions/runs/52729818163/job/163196205616)通过安装包、快捷方式及 52 帧离线演示（测试机使用软件渲染，未捆绑到发行包）。旧 macOS 启动问题已做源码级修复与验证，但本次集成包未在旧系统重新实测。Mac 应用为临时签名，未经 Apple 公证，Windows 包未签名。请核对 SHA-256，若系统拦截可从源码构建。实际会议收音、屏幕共享和跨网云服务不在这轮验收范围内。

### 一键安装本地 ASR（按需）

　　在「设置 → 音频 → 语音识别」选择本地模型，推荐 Fun-ASR-Nano（中文流式可选 Paraformer），点击「同意下载并安装／验证」。程序检查并复用已有环境，按需安装独立 Python、推理依赖和权重，使用内置语音离线试转写后才能标记就绪。默认 ModelScope，可主动切换到作者的 Hugging Face 官方同权重镜像。仅使用云端则无需下载。Nano 权重约 2.15 GB，推理依赖另计；建议 CPU／Mac 预留 10 GB，Windows CUDA 预留 20 GB。Intel Mac 一键安装支持 Whisper，其余模型保留手动环境。Apple 芯片实测 FunASR 本地 MPS、Windows 实测官方镜像 CPU；Windows 默认 ModelScope 补测中、真实 CUDA 与 MOSS 未实测。[安装与平台说明](native/LOCAL-ASR-INSTALL.md)

### 手机遥控

打开电脑上的会议，用手机收音、看双语字幕、点选发言获取回答。手机无需装 App，模型和 API 密钥由桌面端管理。电脑需要保持运行。

![手机遥控演示，宽屏并排显示转写和回答，窄屏可切换两栏](docs/remote-control/remote.gif)

*同一段模拟会议的宽屏与窄屏布局。每次配对只连接一个浏览器标签页。*

1. 在「设置 → 音频」选好识别服务，在「模型」检查翻译与回答配置。要用手机收音，先暂停电脑收音。
2. 打开「设置 → 其他 → 连接浏览器 · 实验 → 跨网 · 4G」，阅读提示后点「开启跨网配对」。手机扫码，或点「复制链接」在自己的浏览器打开。核对两端的六位数字，一致后在电脑确认。
3. 初始只读。在电脑按需开启「允许网页麦克风」「允许网页提问」「自动翻译新发言」。在手机点「网页麦克风」并授权，看到「收音中」后说话。选一句转写，点「回答选中句」。
4. 短暂断网时保持原标签页打开，恢复连接后手动开麦。电脑点「断开并撤销」即可结束。

**跨网**通过 OpenSSH 和第三方临时中继 tunnl.gg 工作，支持手机流量和其他 Wi-Fi，免装证书。中继提供网页脚本，能看到临时地址和连接信息，请只在信任该服务时启用。**局域网**可直连，手机需要信任对应证书。云服务可能计费，使用前请征得与会者同意。桌面隐身不覆盖浏览器。

每次配对随机生成一次性链接。跨网有效 5 分钟，局域网有效 60 秒。二维码与「复制链接」共用地址。示例格式为 `https://<临时子域名>.tunnl.gg/pair/<一次性邀请>`，请勿公开自己的链接。

<a href="docs/remote-control/README.zh-CN.md"><img src="docs/remote-control/guide-zh-CN.png" alt="扫码查看手机遥控指南" width="147"></a>

上方二维码只打开[手机遥控指南](docs/remote-control/README.zh-CN.md)。要连接自己的电脑，请扫软件里生成的码。

### 架构与性能

**Windows x64 安装包从 [Electron 0.2.0-beta.2](https://github.com/JWM0203/MeetingCopilot/releases/tag/v0.2.0-beta.2) 的 190.53 MiB 减到 4.42 MiB（0.3.2），缩小 97.7％。** 原生包不再捆绑 Chromium 和 Node.js。本地模型与 Python 运行环境按需安装，体积另计。

| 环节 | Electron 桌面版 | 原生桌面版 |
| --- | --- | --- |
| 窗口与交互 | Chromium 渲染 React 页面，主进程与页面通过 IPC 通信 | Rust 与 egui 直接绘制双栏窗口、设置和提示，耗时任务在后台处理 |
| 收音 | 经浏览器媒体接口与 Web Audio 处理 | Windows 用 WASAPI 回环，Mac 用 Core Audio 采集播放声音。麦克风可单独启停，支持回声消除、降噪和自动增益 |
| 识别与回答 | Electron 主进程、独立识别进程与本地模型进程协作 | Rust 负责云端 ASR、翻译、回答、资料检索和会话。Mac 通过 Swift 接入系统功能。可选的本地识别和向量推理使用 Python |

下表保留加入手机遥控之前的历史实测。对比的是本机瘦身版 Electron 0.2.0-beta.3 与 Rust 0.3.0-rc.1。没有测量 0.3.0 开启遥控后的内存和启动时间。

| 同机 Windows 11 x64 测试 | Electron beta.3 | Rust RC1 | 变化 |
| --- | ---: | ---: | ---: |
| 安装包 | 152.07 MiB | 3.63 MiB | 减少 97.6％ |
| 解包后的程序目录 | 634.40 MiB | 10.68 MiB | 减少 98.3％ |
| 空闲进程数 | 5 | 1 | 少 4 个 |
| 空闲独占物理内存（USS） | 155.79 MiB | 122.97 MiB | 减少 21.1％ |
| 空闲私有提交量（Private Bytes） | 317.93 MiB | 170.03 MiB | 减少 46.5％ |
| 进程树工作集合计 | 411.27 MiB | 139.25 MiB | 减少 66.1％ |
| 启动到窗口可见 | 263 毫秒 | 283 毫秒 | 多 20 毫秒 |

同一台电脑上，两版各预热一次，再交替运行五轮，表中取中位数。均开启窗口保护，未收音、未加载模型。工作集合计可能重复计算共享内存，比较实际独占内存请看 USS。此轮节省主要来自分发体积和空闲内存，窗口出现稍慢。没有测量长会负载、云端延迟或 Mac 性能。[逐轮数据与测量方法](docs/windows/native/VALIDATION.md#rc1-benchmark) · [架构与音频路径](native/ARCHITECTURE.zh-CN.md)

### 从源码部署原生版

以下命令固定到 0.3.2 发布标签。旧版 Electron 的 npm 命令见[开发](#开发)。新建一个工作目录，按自己的平台运行一段即可。已在同版本仓库根目录的用户可以跳过 `git clone` 和 `cd`。首次构建会下载 Rust 依赖，运行前请退出其他原生版实例。云端方案无需 npm、Node.js 或 Python。

#### Windows x64 · PowerShell 7

准备 Git、[Rustup](https://rustup.rs/) 和 Visual Studio 2022 Build Tools，选择「使用 C++ 的桌面开发」并安装 Windows SDK。以下脚本先运行测试，再生成便携版并启动。

```powershell
git --version
rustup toolchain install 1.95.0-x86_64-pc-windows-msvc --profile minimal
$env:RUSTUP_TOOLCHAIN = '1.95.0-x86_64-pc-windows-msvc'
rustc --version
git clone --depth 1 --branch native-v0.3.2 https://github.com/JWM0203/MeetingCopilot.git MeetingCopilot-0.3.2
cd MeetingCopilot-0.3.2
$dist = ./native/build-windows.ps1 -PortableOnly | Select-Object -Last 1
& (Join-Path $dist 'portable/MeetingCopilot.exe')
```

再次启动时运行 `release/native/<时间戳>/portable/MeetingCopilot.exe`，保留同目录的 `tools` 文件夹。如需生成安装包，安装 NSIS 并将 `makensis.exe` 加入 PATH，运行 `./native/build-windows.ps1`。

#### macOS 14.2 及以上 · 终端

准备 [Rustup](https://rustup.rs/) 和兼容的 Apple Command Line Tools。缺少开发工具时先执行 `xcode-select --install` 并完成安装。以下命令构建当前 Mac 架构，编译 Swift 桥接库并打开生成的应用。

```bash
git --version
xcrun swiftc --version
rustup toolchain install 1.95.0 --profile minimal
export RUSTUP_TOOLCHAIN=1.95.0
export MACOSX_DEPLOYMENT_TARGET=14.2
export CARGO_BUILD_JOBS=2
export RUST_MIN_STACK=33554432
git clone --depth 1 --branch native-v0.3.2 https://github.com/JWM0203/MeetingCopilot.git MeetingCopilot-0.3.2
cd MeetingCopilot-0.3.2
set -o pipefail
log=$(mktemp)
cargo test --release --locked --manifest-path native/Cargo.toml && \
  MC_OUTPUT="$PWD/release/native" bash native/build-macos.sh | tee "$log" && \
  open "$(tail -n 1 "$log")/MeetingCopilot.app"
```

再次启动时打开 `release/native/<构建目录>/MeetingCopilot.app`。麦克风和系统音频权限分别授权。跨架构构建和钥匙串说明见 [Mac 指南](docs/macos/native/README.zh-CN.md)。

**首次配置。** 在「设置 → 音频 → 语音识别」选择识别服务并填写自己的密钥，在「模型」选择翻译和回答服务。不要把密钥写进源码、命令行或提交到仓库。只看界面可在仓库根目录执行 `cargo run --locked --manifest-path native/Cargo.toml -- --demo`，使用虚构会议，不收音、不读取用户配置。

### 直接按键设置快捷键

打开「设置 → 其他 → 快捷键与启动」，点「显示或隐藏」或「框选提问」右侧的键位，直接按组合键，再点「保存」。按 `Esc` 放弃本次录入，按退格键清除绑定。只按普通字母不会注册为全局快捷键。若系统占用或两项重复，请换一组键。

| 操作 | Windows 默认键 | Mac 默认键 |
| --- | --- | --- |
| 显示或隐藏窗口 | `Ctrl+B` | `Ctrl+Option+B` |
| 框选提问 | `Ctrl+Shift+S` | `Ctrl+Option+S` |

![Windows 直接按键设置显示或隐藏快捷键](docs/windows/native/shortcuts.gif)

[查看 Mac 按键录入动图](docs/macos/native/shortcuts.gif) · [更新记录](CHANGELOG.md)

## macOS 原生版

Mac 版通过 Swift 连接菜单栏、钥匙串和 Core Audio。远程桌面中看不到主窗口时，先停止向其他人共享屏幕，再点 Dock 图标或菜单栏声波图标，选「关闭隐身并显示窗口」。普通的「显示主窗口」会保留隐身。

![Mac 原生版的双栏会议、音频设置、快捷键和英文回答](docs/macos/native/meeting.gif)

动图采用虚构会议。点顶部盾牌可立即开启或关闭隐身。按 `Control + Option + B` 可将窗口从自己桌面一起隐藏，再按一次恢复。**录屏和共享软件的支持情况不同。请先用测试内容检查接收端，优先只共享目标窗口。**

在「设置 → 音频 → 输入设备」把「开始转写时」设为「会议声音」，即可转写所选播放设备的声音，麦克风可以保持关闭。该设备上的通知和其他应用声音也可能被转写。**使用云端识别前，请确认这些声音可以发送给服务商。** 在「音频 → 语音识别」配置百炼，在「模型」配置文字服务。点「实时转写」右侧的翻译图标可显示译文，点定稿发言可生成回答。

[构建、两路收音与实测范围](docs/macos/native/README.zh-CN.md) · [English](docs/macos/native/README.md)

## Windows 原生版

安装版和便携版共用同一个原生配置目录。切换前请退出正在运行的原生版。Electron 使用独立目录，可以保留以便回退。

![Windows 原生窗口从双栏转写切换到专注阅读、浅色主题及英文回答](docs/windows/native/meeting.gif)

动图来自 Rust 程序的离线演示，使用虚构对话、预设回答和程序绘制的背景。演示不会打开麦克风、加载真实会议、发起推理请求或启用录屏保护。也可以打开[首屏大图](docs/windows/native/meeting.png)，或将[网页交互原型](docs/prototypes/meeting-desk/index.html)保存到本地体验布局。

[网页稿和原生版同尺寸对照](docs/windows/native/comparison.png) · [原版功能逐项核对与未完成项](docs/windows/native/PARITY.zh-CN.md) · [语音识别设置大图](docs/windows/native/speech.png)

<details>
<summary>快速配置、检测设备与恢复进度</summary>

![快速配置中的方案、模型、音频与确认](docs/windows/native/setup.gif)

首次打开按「方案 → 模型 → 音频 → 确认」设置。可以选百炼搭配 DeepSeek、MiMo、仅转写、本地转写或自定义。点「保存并稍后继续」后，下次启动回到当前步骤。也可以从「设置 → 其他」重开向导。

在普通模式下，音频页的「本地检测」显示音量和麦克风处理状态，不把声音传给识别服务。连接测试使用样例，云端服务商可能计费。保存后可查看每个服务最近的结果、耗时和排查建议。复制诊断时会排除密钥、请求编号和服务商返回的原文。更改服务地址会清空该栏的旧密钥。MiMo 分段语音和文本使用同一官方地址时，可手动复制语音密钥到空白文本栏。

</details>

### 开始后没有文字，先看这两处

1. **设置 → 音频 → 语音识别 → 试转写**。选好语音识别方式后，点「试转写」。内置短语音应返回「测试」或「Test」，结果只显示在设置页。这个操作不开麦克风，也不采集电脑声音。云端模式只发送内置样本，服务商可能计费。百炼的地址和密钥要来自同一工作空间。
2. **设置 → 音频 → 输入设备 → 本地检测**。在会议软件里播放声音，观察「会议声音」的电平。对着麦克风说话，观察「我的麦克风」的电平。检测只在本机进行。戴耳机或使用外接音箱时，把「播放设备」选为会议软件实际使用的输出。

「开始转写时」默认选「会议声音」，同一播放设备上的其他应用也可能被转写，显示为「对方」。当面交谈可选「仅麦克风」，需要记录双方时选「会议声音和麦克风」。保存后用顶栏播放键或空格开始和暂停。麦克风图标和 `M` 单独控制自己的声音，标为「我」。使用云端识别时，开启的输入会送往所选服务。

本地模型首次加载可能需要下载。转写栏会显示加载、连接或未检测到声音等状态。暂停会释放设备，已收到的声音可能稍后才出字。准备中断、设备掉线或服务报错时，点状态查看详情。

### 在一场会议里怎么用

1. 打开齿轮，进入「音频 → 语音识别」选择识别方式。输入、识别和双语转写都在「音频」里，「模型」只管回答、翻译和视觉。只做转写可以留空回答模型。按需选择输入并保存。在录音中主动更换麦克风，保存后会尝试切换设备。断开、报错或切换识别服务后需要手动重开。
2. 点左栏发言，或跨句拖选后提问。右栏先显示建议开头，切到「标准」可阅读后文。按 `F` 专注阅读，按 `T` 切换双语转写，按 `/` 追问。响应仍在生成时可以停止。
3. 从输入框旁的加号导入简历、岗位说明，或发起截图提问。在「资料库」选择文件夹，按会议限定检索范围。会议名菜单可切换、重命名、导出、删除和撤销删除。
4. **透明度与齿轮之间的盾牌**一直可见。勾表示系统读回保护已开，斜线表示已关，问号表示无法确认。点击一次立即切换并记住选择。「设置 → 其他」的隐身开关与盾牌同步，取消其他改动不会撤销这次切换。**关掉保护后，共享方可能立即看见内容。**
5. 打开设置后，拖动「设置」标题栏或左侧露出的面板即可移动整个窗口。单击左侧返回会议。右键任务栏通知区域的图标，鼠标旁会弹出[四项快捷菜单](docs/windows/native/tray.png)。可显示或隐藏主窗口、打开设置、进入音频设置或退出。按 Esc 或点击菜单外即可收起，已隐藏的主窗会保持隐藏。左键单击托盘图标可恢复主窗。
6. 在「设置 → 其他 → 反馈」打开 GitHub 问题页或小红书项目帖。应用不会代你提交内容。反馈前请遮住密钥和会议资料。
7. 在「设置 → 其他 → [软件更新](docs/windows/native/updates.png)」查看当前版本，点击「检查更新」查询 GitHub。也可开启「启动时检查更新」并保存，默认关闭。有适用于当前 Windows 或 macOS 架构的新版原生包时，齿轮旁会出现小圆点。「同时提醒 Beta 版本」默认关闭，开启后会明确标注预发布版。点击「查看发布页」自行下载，程序不会自动安装或重启。检查仅查询公开发布信息，不发送密钥、录音或会议记录。

**翻译和回答。** 在「模型」配置文本服务。将鼠标停在发言上，点翻译图标即可单句翻译。按 `T` 翻译最新一句及后续发言。中文译为英文，英文译为简体中文，中英混合时按句子的主要语言决定方向。旧记录里与原文重复的译文不再显示，点单句翻译可重新获取。点击原句生成回答。官方 DeepSeek 和 MiMo 的受支持模型在翻译时关闭思考，回答保留原有策略。查看[打包版的翻译与回答实测](docs/windows/native/translation.png)。

**切换当前回答。** 点回答下方的 `EN` 或「中」，第一次切换只把当前回答交给文本模型翻译，原文保留。再点可直接切回，无需再次调用模型。后续回答也会沿用选中的语言。复制和导出使用当前显示的版本。

**麦克风处理**随收音启动。回声消除在本机使用所选播放设备的声音作参考，未指定时跟随系统默认设备，降噪和自动增益只处理麦克风信号，不改系统音量。关闭「会议声音」仍可消回声，参考音频不会单独送去转写。若播放设备不可用，「设置 → 音频」会显示仅降噪和自动增益。恢复设备后重新打开麦克风。

**共享前请只选要演示的文档窗口。** 本机实测，共享文档窗口时接收端只看到文档。直接共享 MeetingCopilot 时，接收端先看到下方背景，随后变黑。系统文件框、输入法、托盘及其他程序提示可能单独出现。请先用无敏感信息的画面核对实际接收端与录制回放。

`Ctrl+B` 只控制显隐。顶栏、设置和悬停提示都画在主窗口内。独立托盘菜单在显示前单独应用窗口保护。下图截自本机两个浏览器之间的实际桌面共享。左侧关闭保护，右侧开启保护，蓝色是测试背景，白块用于确认视频仍在更新。

![同一台 Windows 电脑上的共享接收端对照，左侧可见 ASR 下拉菜单，右侧只有测试背景](docs/windows/native/share-check.png)

<details>
<summary>看透明度、深浅主题与专注模式</summary>

![同一原生窗口中调整面板透明度和主题](docs/windows/native/appearance.gif)

点[顶栏百分比](docs/windows/native/quick-appearance.png)即可拖动滑杆、选择通透（15%）、默认（55%）、清晰（80%）、实色（100%），或独立切换背景磨砂。文字保持原本的颜色。实色暂时停用磨砂，降低透明度后恢复原偏好。演示提供桌面、会议、文档三种背景，日常使用直接透出真实窗口，效果取决于 Windows 合成器。设置内还可调整主题、字号和界面语言。

</details>

### 云端和本地语音识别

![音频页中的四种语音识别模式和资料库](docs/windows/native/models.gif)

| 识别方式 | 模型或服务 | 本机要求 |
|---|---|---|
| 本地实时 | Fun-ASR-Nano、中文 Paraformer 流式、实验性 MOSS-Transcribe-Diarize | Windows x64、Apple 芯片 Mac 支持一键安装验证，Intel Mac 保留手动环境 |
| 本地 Whisper | 默认 large-v3-turbo，支持用 `MC_WHISPER_MODEL` 指定已有目录 | 三种平台均支持一键安装验证；CPU 回退 |
| 云端流式 | 百炼 fun-asr-realtime、paraformer-realtime-v2 或兼容服务 | WebSocket 地址和独立密钥 |
| 云端分段 | MiMo mimo-v2.5-asr 或兼容服务 | HTTPS 地址和独立密钥，发送语音片段 |

原生窗口、WASAPI 采集、网络请求、会话、资料检索与窗口管理由 Rust 处理。云端方案无需 Python、Node.js、Electron 或 WebView。Python 只参与可选的本地推理。Whisper 改用 faster-whisper，原有 ONNX 缓存需要另行准备兼容权重。资料库内置关键词检索，可选本地 E5 向量模型。

选择本地转写后，回答、翻译、摘要、预热、截图和资料引用仍可能把相关内容发往已配置的服务。测试连接也可能计费。新版本把密钥配置和检索索引用 Windows DPAPI 加密。会话、导入材料和摘要保存在本机明文 `sessions.json` 中，导出的 TXT 只包含会议名称、转写、译文和问答。

### 迁移与回退

原生配置目录为 `%APPDATA%\MeetingCopilotNative`。从「设置 → 资料库 → 导入旧版会话副本」选择旧版的 `sessions.json`。密钥需重新填写，资料库目录和会议范围需重新选择。要回退，完整退出原生版后启动旧版即可。两边的新增会话不会自动同步。

详见[原生版本结构与验收条件](native/ARCHITECTURE.zh-CN.md)和[本轮实测、依赖与待验收项](docs/windows/native/VALIDATION.md)。已做本机扬声器与麦克风测试、同机 WebRTC 共享和独立桌面录屏。百炼流式识别、DeepSeek 翻译与回答、MiMo 视觉问答均通过短样例实测。跨设备会议、长时间双路采集和 MiMo 分段语音线上识别仍待验收。

## Electron 0.2.0-beta.2 — 2026 年 11 月 2 日发布

- **新增：** 可选多文档 RAG 资料库、每会话资料范围（默认关闭）、会话删除撤销与 TXT 导出。
- **改进：** 深浅中性色玻璃界面、仅调整面板背景的透明度、清晰文字、直接可见的翻译/回答按钮及窗口内悬浮提示。
- **修复：** 切换会话/清空后的旧选区浮层、窗口边缘浮层裁切、ASR 恢复后的残留警告、音频启停清理、异步结果串会话及服务商兼容。RAG 整合包含索引一致性、逐文件容错、先限定范围再排序、工作进程恢复和真实越界软链接回归测试。
- **调整：** 采集保护设置改为下次启动生效，当前状态单独显示。新用户或缺少设置时默认开启，已有明确关闭选项保留。

[0.2.0-beta.2 已作为预发布版本发布](https://github.com/JWM0203/MeetingCopilot/releases/tag/v0.2.0-beta.2)，提供未签名的 Windows x64 安装版、免安装版及 SHA256 校验文件，不提供 macOS 安装包。完整变更、贡献来源和限制见[中英文更新记录](CHANGELOG.md)，界面细节见[UI 更新说明](docs/user/UI_UPDATE.md)。

## 贡献致谢

感谢 [@Lupine666](https://github.com/Lupine666) 在 [PR #3](https://github.com/JWM0203/MeetingCopilot/pull/3) 中贡献本地多文档 RAG、资料索引管理、每会话范围与回答引用。本版本在该贡献基础上进行了审查、修复和整合，并非原 PR 直接合并。感谢 [@rcdfrd](https://github.com/rcdfrd) 在 [PR #4](https://github.com/JWM0203/MeetingCopilot/pull/4) 中提出 DeepSeek thinking 控制与模型迁移的兼容性修复，本版本参考了该贡献；该 PR 未直接合并。

## 已发布的 Electron 版本仍在下次启动时应用隐身设置

采集保护对**新用户或缺少该设置的配置默认开启**；已有用户明确保存的关闭选项会保留。界面分别显示**当前运行状态**和**下次启动设置**。修改开关只保存下次启动的偏好，不会立即改变本次保护状态，也不会自动重启或重建窗口。保存后请先完成当前工作，选择**退出**（不是隐藏或最小化到托盘），再重新打开应用；此前当前状态保持不变。

采集保护是尽力而为，不保证完全隐身。共享敏感内容前，请确认当前状态，并用无敏感信息的示例实测正在使用的共享/录屏软件。详见[更新说明与验证边界](docs/user/FEEDBACK_FIXES.md)。

## 下载

> 以下下载、配置、功能和开发说明适用于 Electron 旧版。使用原生版请参阅[安装包选择](#选择安装包)。

**普通用户**：下载安装包直接用——不需要 Node.js、不需要 Python、不用敲命令。
**开发者**：跳到 [开发](#开发) 一节，从源码运行。

**[⬇ 下载 0.2.0-beta.2（预发布）](https://github.com/JWM0203/MeetingCopilot/releases/tag/v0.2.0-beta.2)**

| 文件 | 类型 | 适合 |
|---|---|---|
| `MeetingCopilot-<版本>-win-x64.exe` | 安装版（NSIS，当前用户） | 常规使用——带开始菜单和桌面快捷方式，可原地升级 |
| `MeetingCopilot-<版本>-win-x64-portable.exe` | 免安装版 | 不想装东西；注意设置仍保存在 `%APPDATA%` |

**系统要求**：Windows 10 / 11（x64），无需管理员权限，另需你自己的 API Key——MeetingCopilot 采用 BYOK 自带 Key 模式，不代收任何费用。

> ⚠️ **当前 Beta 版本尚未做代码签名**，Windows SmartScreen 会弹出提醒。确认文件来自官方发布页后，点「更多信息」→「仍要运行」。每个 `.exe` 旁都有同名的 `.exe.sha256`（CI 构建时算出的哈希），可用 `Get-FileHash .\MeetingCopilot-<版本>-win-x64.exe -Algorithm SHA256` 核对。

> 🍎 **macOS**：本次没有提供安装包。macOS 支持从源码运行，见 [INSTALL_MACOS.en.md](docs/user/INSTALL_MACOS.en.md)。

**用户文档**：[快速开始](docs/user/QUICK_START.zh-CN.md) · [API Key 指南](docs/user/API_KEYS.zh-CN.md) · [故障排查](docs/user/TROUBLESHOOTING.zh-CN.md) · [Windows 安装与数据位置](docs/user/INSTALL_WINDOWS.zh-CN.md)

---

![实时演示：边说边转录 + 自动回答](docs/demo.gif)

*真实录屏（非摆拍）：面试官话还没说完，左栏灰色实时字幕已经跟上；说完自动触发右栏回答，内容严格贴合你的简历、可直接照着念。*

### 🎬 三分钟真实使用实录

[![点击观看演示视频](docs/video-poster.jpg)](docs/MeetingCopilot-demo.mp4)

*点击观看（带声音）：拿一个英文播客和一个中文视频当"对方"——中英双语实时转录、内联翻译、中英文自动回答，屏幕上实测端到端延迟 0.94 秒。*

## 5 分钟快速配置

首次启动会自动打开配置向导——一个普通的、能被屏幕共享看到的窗口，方便别人远程帮你。一共五步：

1. **欢迎**——说明 BYOK 自带 Key 模式、API Key 是什么，以及哪些内容会离开你的电脑。在这里选中文 / English，选中的就是应用界面语言。
2. **选择方案**——*低延迟推荐*（阿里云百炼实时识别 + DeepSeek 回答，2 个 Key）、*极简配置*（MiMo 一个 Key 兼顾两者，Beta）、*只使用实时转写*（1 个 Key）、*高级配置与本地模式*（什么都不改，自己进设置配）。
3. **配置服务**——卡片内自带图文教程：打开官方 Key 页面 → 粘贴 → 点「保存并测试连接」。Key 会先用系统凭据服务加密再落盘。
4. **连接测试**——带音量条的检测卡片确认应用能听到电脑声音，可选启用麦克风通道，并逐项列出还差什么。
5. **完成**——整套方案作为一次设置写入，主界面随即打开。

![配置向导第 2 步：选择使用方案](docs/setup-wizard.png)

*第 2 步「方案」：两张卡片直接说清楚每种方案要注册几个平台、要几个 Key，默认选中「低延迟推荐」；本地模式不占版面，收在下方的「高级配置与本地模式」链接里。*

![配置向导第 3 步：配置服务](docs/setup-keys.png)

*第 3 步「服务配置」：一项服务一张卡片，官方密钥页面、官方文档、图文教程都在卡片里，不用另开浏览器找。粘贴后点「保存并测试连接」，Key 先经系统凭据服务加密再落盘。*

然后：放一段有人说话的声音，点 **▶ 开始**，在任意一句上点 **⚡答**。完整走查见 [QUICK_START.zh-CN.md](docs/user/QUICK_START.zh-CN.md)。

配置向导随时可以重开：*⚙ 设置 → 重新运行配置向导*；应用内的 **帮助与教程**（托盘菜单或设置里）提供同样内容，离线可读。

![设置面板](docs/settings.png)

## 功能亮点

- 🎧 **直接听对方的声音，不进会**：Windows 采集系统回环音频；macOS 使用可选择的音频输入（会议/系统声音可通过 BlackHole 等虚拟设备路由）。麦克风为独立通道，可单独转录你自己的发言。
- ⚡ **四类转录后端随心切**：本地侧车（FunASR 默认；MOSS-Transcribe 0.9B 实验）· 本地 Whisper turbo（离线兜底，DirectML GPU）· 阿里云 `fun-asr-realtime`（云端逐字流式）· MiMo 按段。FunASR 说话中即出灰色实时字幕，MOSS 在停顿后整句输出。
- 🌍 **中英双语开箱即用**：一场会里中英夹着说，转录自动识别语言切换，不用动任何设置；答案语言点一下 `答:EN` 就切成英文提词，照样贴合你的简历——外企英文面试直接用。
- 🌐 **界面中英文一键切换**：按钮、提示、对话框、状态栏全部有中英两套文案，在 *设置 → 外观 → 界面语言* 里切换；首次启动自动跟随系统语言。界面语言与答案语言互相独立——可以英文界面配中文答案，反之亦然。
- 🧠 **第一人称提词式回答**：自带 key（BYOK），任何 OpenAI 兼容大模型均可（推荐 DeepSeek）。答案就是你能一字不改念出来的话——先结论后要点；行为题按 STAR 展开；技术题先思路再关键点、必要时给复杂度；绝不编造简历之外的经历。
- 📄 **简历 / 岗位 JD 双槽按会话导入**：支持 `.md/.txt/.docx/.pdf`，在本地解析；回答请求使用的资料内容会发送给所配置的模型服务商。自动识别题型（行为 / 技术 / 寒暄）并附零延迟提示。
- 🔁 **滚动面试备忘**：每次回答后异步更新一份结构化备忘（已问问题 / 我已声称的事实 / 面试官关注点），一小时的面试前后不打架，每次请求的 token 数恒定不膨胀。
- 🚀 **前缀缓存预热**：点 ▶ 的同时发出一条 1-token 请求，提前建好大模型的 KV 前缀缓存，第一个真实问题直接命中（DeepSeek `prompt_cache_hit_tokens` 实测验证），采集期间自动保温。
- 🖼️ **框选截图问答**：拖框选中屏幕区域，交给配置的视觉模型问答。选区过程仍有已知单帧/任务栏暴露限制，不保证录屏不可见；请先实测正在使用的录屏方式。
- 🥷 **采集保护**：下次启动生效的内容保护设置，配合全局快捷键隐藏/呼出；修改设置不会立即切换本次运行的保护状态。Windows 可在受支持的采集方式中排除窗口；macOS 面对新版 ScreenCaptureKit 无法保证完全隐身。
- 🩺 **连接测试、服务状态与本地诊断**：一键分辨是 Key、网络还是账号的问题（14 个统一错误代码）；诊断报告在本机生成，不含 Key、转写和简历内容。
- 🔔 **系统托盘**：显示/隐藏窗口、开始/停止转写、新建会话、设置、服务状态、帮助、退出，全在托盘菜单里，不占任务栏。开机自动启动为可选项，默认关闭。
- 🌗 **深色 / 浅色 / 跟随系统**三主题，答案区三档大字体，延迟 HUD，转录内联翻译，多会话隔离（每场会议独立的转录 + 对话 + 资料）。

| 深色 | 浅色 |
|---|---|
| ![深色主题](docs/main-dark.png) | ![浅色主题](docs/main-light.png) |

### 界面语言一键切换（中 ⇄ 英）

![界面语言从中文切换到英文](docs/language-switch.gif)

*设置 → 外观 → 界面语言：整个界面——标题栏、面板、悬浮提示、系统对话框——瞬间切换。英文界面截图见 [README.md](README.md)。*

### 同一场会里的中英双语

![双语演示：中英自动切换识别](docs/demo-bilingual.gif)

*先一个中文问题、再一个英文问题——同一会话、零设置改动，本地转录自动识别语言切换（都在 1.6 秒左右上屏）；点一下 `答:EN`，英文答案照样严格贴合同一份简历。*

![英文回答](docs/bilingual.png)

## 转录后端

| 后端 | 延迟 | 费用 | 隐私 | 说明 |
|---|---|---|---|---|
| 阿里云 `fun-asr-realtime`（**安装包用户推荐**） | 最佳 | 按量 | 云端 | 逐字流式，服务端断句带标点，零安装 |
| MiMo 按段 | ~1 s/段 | 按量 | 云端 | 简单的按句云端转录；同一个 Key 还能兼顾 AI 回答 |
| **本地 FunASR 流式**（源码运行时的默认值） | ~1.2–1.8 s | 免费 | ✅ 完全本地 | `Fun-ASR-Nano`（中英双优+标点）或 `paraformer` 真流式（纯中文，字幕更跟手） |
| MOSS-Transcribe-Diarize 0.9B（实验） | 停顿后整句 | 免费 | ✅ 完全本地 | 50+ 语言、热词、长会议/说话人分离能力；本应用实时模式只取转写文本 |
| 本地 Whisper turbo | Windows 支持的 GPU 上约 2 s | 免费 | ✅ 完全本地 | Windows 用 DirectML；其他平台 CPU 回退 |

**该选哪个？** 用安装包的话就用**云端**后端：填一个 API Key 就能跑，别的什么都不用装。**本地**后端属于进阶选项——免费、完全私密，但需要你自己准备 Python 环境并等模型权重下载，安装包不包含这些。

## 本地 ASR 与高级配置

### 各后端的环境要求

| 组件 | 要求 |
|---|---|
| 操作系统 | Windows 10 / 11，或 Apple 芯片 macOS 14+ |
| 云端转录（**推荐**） | 阿里云百炼（DashScope）key，或 MiMo key |
| 大模型 | 任意 OpenAI 兼容 API key——推荐 DeepSeek（快、便宜、带前缀缓存） |
| 本地流式转录 | Python 3.10/3.11 + `funasr` + `torch`；支持 CUDA、Apple MPS 或 CPU 回退 |
| MOSS 实验转录 | 独立 Python 3.12 环境；NVIDIA CUDA BF16 优先，失败自动回退 CPU |
| 本地 Whisper（离线兜底） | `whisper-large-v3-turbo` ONNX 权重；Windows 用 DirectML，其他平台用 CPU |
| 从源码运行 | Node.js ≥ 20 与 npm |

音频采集方式、Python 环境、隐身行为和快捷键因系统而异——每个系统有自己目录下的专属指南：

| 平台 | 音频采集 | 隐身 | 指南 |
|---|---|---|---|
| 🪟 **Windows 10 / 11** | 系统回环——零配置 | 窗口对采集不可见 | **[docs/windows/SETUP.zh-CN.md](docs/windows/SETUP.zh-CN.md)** |
| 🍎 **macOS 14+（Apple 芯片）** | 输入设备 + [BlackHole](https://github.com/ExistentialAudio/BlackHole) 路由 | 尽力而为（ScreenCaptureKit 可能捕获） | **[docs/macos/SETUP.zh-CN.md](docs/macos/SETUP.zh-CN.md)** |

### 本地流式 FunASR

一次性配好 Python 环境后，应用会**自动拉起并回收**引擎（`tools/funasr_stream_server.py`，`ws://127.0.0.1:10097`）——在设置里选中预设即可。当前选中的模型首次运行时从 ModelScope 自动下载（paraformer 约 880 MB，Nano 约 1.7 GB）。`--device auto` 自动选择 CUDA / Apple MPS / CPU，失败自动退回 CPU。

- **Windows**（conda 环境，NVIDIA 显卡）：见 [docs/windows/SETUP.zh-CN.md](docs/windows/SETUP.zh-CN.md#本地流式-funasr默认转录后端)
- **macOS**（项目 `.venv`，Apple MPS）：见 [docs/macos/SETUP.zh-CN.md](docs/macos/SETUP.zh-CN.md#本地流式-funasr默认转录后端)

Python 装在别处时，设置环境变量 `MC_FUNASR_PYTHON` 指向完整路径即可。

### MOSS-Transcribe-Diarize 0.9B（实验）

MOSS 是整段生成模型，不是原生流式 ASR。本应用会在一句话结束后调用独立侧车 `tools/moss_asr_server.py`，避免高频重跑造成显存抖动。默认优先使用 CUDA BF16，CUDA 初始化或推理失败时回退 CPU；现有 FunASR 环境和默认设置完全不变。

- **Windows**：见 [docs/windows/SETUP.zh-CN.md](docs/windows/SETUP.zh-CN.md#实验moss-transcribe-diarize-09b)
- 自定义解释器：设置 `MC_MOSS_PYTHON`；强制设备可设置 `MC_MOSS_DEVICE=cuda:0` 或 `cpu`。

### 本地 Whisper turbo

把 [`onnx-community/whisper-large-v3-turbo-ONNX`](https://huggingface.co/onnx-community/whisper-large-v3-turbo-ONNX) 放到 `<userData>/models/onnx-community/whisper-large-v3-turbo-ONNX/`——Windows 为 `%APPDATA%/MeetingCopilot/`，macOS 为 `~/Library/Application Support/MeetingCopilot/`（`encoder_model_fp16.onnx`、`decoder_model_merged_quantized.onnx` 及 config/tokenizer 等文件）。编码器在 Windows 走 DirectML，其他平台走 CPU。

### 云端接入地址

- **阿里云百炼**：地址 `wss://dashscope.aliyuncs.com/api-ws/v1/inference`，模型 `fun-asr-realtime` 或 `paraformer-realtime-v2`。
- **MiMo**：`https://api.xiaomimimo.com/v1`，模型 `mimo-v2.5-asr`。

## 隐私

- API key 使用 Electron `safeStorage`（Windows DPAPI / macOS Keychain）加密落盘，永远不进渲染进程。
- 全部数据位于 Electron 的用户数据目录（Windows：`%APPDATA%/MeetingCopilot/`；macOS：`~/Library/Application Support/MeetingCopilot/`）。无遥测、无账号、无服务器。
- 用本地转录后端时，音频不出你的电脑；大模型自带 key，转录文本只发给你自己配置的服务商。
- 诊断报告在本机生成，不含 Key、转写和简历内容，可以直接贴到公开 issue。

## 开发

下面的 npm 命令用于旧版 Electron。构建 Rust 版请看[原生版命令行部署](#从源码部署原生版)。

```bash
git clone https://github.com/JWM0203/MeetingCopilot.git
cd MeetingCopilot
npm install        # postinstall 自动应用 patches/（transformers.js 补丁，勿删）
npm run build      # 构建 main + preload + renderer 到 out/
npm start          # 跨平台；Windows 也可使用 start.bat
```

从源码运行同样会先进配置向导。设置 `MC_DEV_DEFAULT_LOCAL_ASR=1` 可跳过向导，直接用本地 FunASR 默认值进入主界面。

```bash
npm test            # 单元测试（prompt 组装 / VAD / 持久化 / 文档解析 / 流式协议 / 托盘 / 链接）
npm run typecheck   # 双 tsconfig（主进程 + 渲染层）
npm run dev         # vite HMR 开发模式
npm run verify      # typecheck + 测试 + 构建，提交前的统一闸门
npm run dist:dir    # 免打包构建到 release/win-unpacked
npm run dist:win    # 生成 nsis 安装包与免安装版
npm run smoke:packaged        # 启动打包后的 exe，验证两条启动路径
node tools/rt-asr-smoke.mjs   # 流式转录协议冒烟（需设 MC_RT_URL / MC_RT_KEY）
```

开发者的分平台环境配置（Python 环境、音频路由、隐身）：[docs/windows/SETUP.zh-CN.md](docs/windows/SETUP.zh-CN.md) · [docs/macos/SETUP.zh-CN.md](docs/macos/SETUP.zh-CN.md)。

> 🇨🇳 国内 npm / Electron 下载慢时，在项目根目录建 `.npmrc`：
> `registry=https://registry.npmmirror.com` 和
> `electron_mirror=https://npmmirror.com/mirrors/electron/`。

架构一句话：Electron 主进程（窗口 / 隐身 / 托盘 / IPC / LLM 路由 / ASR 宿主）→ ASR 引擎全部跑在 **utilityProcess** 里（绝不进主进程——DirectML 推理在主进程会挂死）→ React 渲染层（左转录 + 右回答双栏）；所有状态存本地 JSON 文件，绝不用 DOM 存储。

## 免责声明

本工具面向个人学习与辅助用途。会议 / 面试中能否使用实时辅助，取决于你所在地的法律与对方的规则——使用本软件产生的一切后果由使用者自行承担。

## 协议

**[Apache License 2.0](LICENSE)**——在协议条款下可自由使用、修改、再分发，包括商业用途。

## 支持作者

开源不易，好用可以请作者喝杯奶茶！

| 支付宝（Alipay） | 微信支付（WeChat Pay） |
| :---: | :---: |
| <img src="docs/media/author-support-qr.jpg" alt="支付宝打赏二维码" width="200"> | <img src="docs/media/author-support-wechat-qr.jpg" alt="微信支付打赏二维码" width="200"> |
