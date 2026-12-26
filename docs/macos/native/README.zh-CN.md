# macOS 原生版 0.3.0

**[Apple 芯片版 DMG](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-Native-0.3.0-macos-arm64.dmg)** · **[Intel 版 DMG](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-Native-0.3.0-macos-x64.dmg)** · [SHA-256 校验清单](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/SHA256SUMS.txt)

　　在苹果菜单中打开「关于本机」。M 系列芯片选 arm64，Intel 处理器选 x64。也可下载 [Apple 芯片版 ZIP](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-Native-0.3.0-macos-arm64.zip) 或 [Intel 版 ZIP](https://github.com/JWM0203/MeetingCopilot/releases/download/native-v0.3.0/MeetingCopilot-Native-0.3.0-macos-x64.zip)。
　　**Mac 安装（macOS 14.2 及以上）**　打开 DMG，将 MeetingCopilot 拖入「应用程序」，推出磁盘映像后从「应用程序」启动。使用 ZIP 时，先解压再将 `MeetingCopilot.app` 拖入「应用程序」。应用使用临时签名，未经 Apple 公证。
　　0.3.0 应用已分别在两种架构的 macOS 15 上[启动并生成 48 帧离线演示](https://github.com/JWM0203/MeetingCopilot/actions/runs/50225402038)。[Apple 芯片版](https://github.com/JWM0203/MeetingCopilot/actions/runs/51964591379) 和 [Intel 版](https://github.com/JWM0203/MeetingCopilot/actions/runs/51962890670/job/160659973604) 都通过了挂载、复制、架构和签名校验。

现有 Electron 版可继续使用。原生版使用独立的配置与会议目录，首次启动会打开配置向导。没有预装密钥、Python 或模型权重。

![Mac 版会议窗口、语音识别设置与中英文切换](meeting.gif)

动图来自 Mac 应用的离线演示。对话和回答均为预置样本，背景由程序绘制。动图只展示交互和排版。

## 开始使用

1. 启动 MeetingCopilot.app。打开「设置 → 音频 → 输入设备」选择两路设备。系统声音来自所选播放设备，麦克风来自所选输入设备。使用默认设备时，切换耳机后请重新打开输入。「会议声音」包含同一设备上其他应用的声音和通知。开启云端转写前，请确认这些声音可以发送给服务商。
2. 打开音频设置和刷新设备时，应用只读取设备名称和输入输出方向。选择「本地检测」只显示对应通道的音量，不上传录音。测试电平时，分别播放一小段普通音频、对麦克风说一句话。macOS 可能分别请求麦克风和系统音频权限。麦克风回声消除也会用到系统播放参考。可以在「系统设置 → 隐私与安全性」里检查「麦克风」和「屏幕与系统音频录制」。授权后重新打开试听，如系统提示则退出后重开应用。
3. 在「音频 → 语音识别」选择云端流式、云端分段、本地流式或本地分段。云端需要对应服务的密钥。本地识别需要单独安装所选模型依赖并填写 Python 解释器的绝对路径。先用内置样本检查转写，再开启需要的输入。测试云端识别会向对应服务发送样本，可能计费。
4. 在「模型」里配置文字和视觉服务。翻译和回答共用文字服务。使用 DeepSeek 时，翻译请求关闭思考。点击「实时转写」右侧的翻译图标可显示另一种语言，点击已定稿的发言可请求回答。需要自动回答时，开启「持续回答」。重启后需重新开启翻译和持续回答。应用不会自动读取 Windows 密钥或会议记录。
5. 菜单栏声波图标可显示或隐藏主窗口、前往设置或音频、退出。默认全局快捷键为 `Control + Option + B`（显示或隐藏）和 `Control + Option + S`（框选）。应用内用 `Command + ,` 打开设置。

## 直接录入快捷键

在「设置 → 其他 → 快捷键与启动」点当前键位，按住 `Command` 再按 `B`，界面会显示 `Cmd+B`。点「保存」才会更改全局绑定。按 `Esc` 取消本次录入，按退格键清除。如果系统已经占用这个组合，原绑定会保留。也可以使用单独的功能键，部分键盘需同时按住 `Fn`。

![从默认快捷键切换到 Cmd+J](shortcuts.gif)

[双语转写大图](meeting.png) · [语音识别设置](speech.png) · [快捷键设置](shortcuts.png)

## 远程桌面里点了图标却看不到窗口

如果应用已经在运行，隐身会让远程桌面看不到窗口。再次点 Dock 图标，或点屏幕顶部的声波图标。确认没有向其他人共享屏幕后，选「关闭隐身并显示窗口」。普通「显示主窗口」保留隐身状态。本机使用时可以直接点窗口顶部的盾牌。

日常使用请打开 `MeetingCopilot.app`。如果你在系统权限列表里看到 `MeetingCopilotAudioTest`，那是独立的开发测试工具。它的授权不会转给主程序。

## 共享与数据

点顶部盾牌或「设置 → 其他 → 隐身模式」可立即切换。带勾的盾牌代表程序已启用受保护图层，带斜线表示关闭。开启时会暂停背景磨砂和窗口阴影，关闭时自动恢复。如果图层失效，程序会清空普通画面，只显示恢复操作。请先停止共享再恢复窗口。菜单栏图标、系统对话框和输入法属于独立界面，仍可能被看到。

默认快捷键 `Control + Option + B` 会连本机窗口一起隐藏。共享前请用无敏感信息的内容检查接收端和录像，优先只共享目标窗口。参见 Apple 的[受保护视频图层](https://developer.apple.com/documentation/avfoundation/avsamplebufferdisplaylayer)、[旧窗口共享接口](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum/none)和[系统音频权限说明](https://developer.apple.com/documentation/coreaudio/capturing-system-audio-with-core-audio-taps)。

原生版数据在 `~/Library/Application Support/MeetingCopilotNative/`。设置和资料索引使用 AES-GCM 加密，密钥存于登录钥匙串。会议记录保存在本地 `sessions.json`，为明文。请勿公开上传整个目录。替换临时签名的应用时，macOS 可能再次请求登录钥匙串密码。请只在系统弹窗内输入。

## 从源码构建

需要 macOS 14.2 或以上、带有兼容 SDK 的 Apple Command Line Tools 和 Rust。已验证环境为 Intel Mac、macOS 15.4、SDK 15.5 和 Rust 1.95.0。在仓库根目录运行以下命令。

```bash
cd native
export MACOSX_DEPLOYMENT_TARGET=14.2
cargo test -j 2 --release --locked
bash build-macos.sh
```

在 Intel Mac 上为 Apple 芯片构建时，先运行 `rustup target add aarch64-apple-darwin`，再执行 `MC_MAC_ARCH=arm64 bash build-macos.sh`。脚本校验主程序与 Swift 桥接库的架构。

程序将所选架构的应用、ZIP 和 SHA-256 写入 `release/native/` 的独立子目录。使用 `codesign --verify --deep --strict MeetingCopilot.app` 检查本地构建。应用只使用临时签名，尚未完成 Developer ID 签名和 Apple 公证。若系统阻止下载包，请使用本机源码构建，不必关闭系统安全设置。

## 复现界面测试

在 Mac 桌面登录后，从 `native` 目录运行。测试会短时创建空窗口和菜单栏图标，不读取会议或设备音频。把测试拼接在桥接文件之后，可以直接检查私有的窗口和菜单状态。

```bash
work="$(mktemp -d)"
cat macos/Bridge.swift tests/mac-surface.swift > "$work/main.swift"
xcrun swiftc -swift-version 5 -target "$(uname -m)-apple-macosx14.2" "$work/main.swift" macos/Audio.swift macos/Protection.swift -o "$work/test-ui"
"$work/test-ui"
```

已安装到用户应用目录时，可用 `open -n -W ~/Applications/MeetingCopilot.app --args --demo --record "$work/frames"` 输出 48 张离线界面图。真实设备测试请使用「音频」页试听。远程操作时，确认所选输入确实能收到说话声，远程电脑的麦克风不一定会传给 Mac。

### 隐身和语音链路复测

在 `native` 目录运行下列命令。需要已缓存的 Rust 依赖和 macOS 的 Tingting 语音。构建时合成短句，默认测试只用虚构会议检查六个画面，不播放语音，不收音，不调用云服务。

```bash
out="$(mktemp -d)"
bash tests/macos/build.sh "$out"
bash tests/macos/run.sh "$out"
```

开发测试程序与日常使用的程序分开。需要测试云端时，须同时指定 `MC_QA_PAID=fixture-only` 和 `--paid-audio`，通过私有管道传入服务配置。`player` 取测试播放器的混音，`device` 和 `mixdown` 只回采测试进程。三种路径都关闭麦克风，设备路径失败不会自动切换到混音。测试应用有独立的系统音频授权，测试调用可能计费。首次运行最多等待 120 秒，设备就绪后才开始计算 11 秒测试时长。不要在命令行、仓库或截图中放密钥。

## 验证范围

0.3.0 在两种芯片的 macOS 15 上分别完成 Rust 测试、校验签名、解压启动和 48 帧离线演示。本轮没有使用个人钥匙串、真实麦克风、跨网云服务或共享屏幕。[手机遥控指南](../../remote-control/README.zh-CN.md)

### 历史测试

- RC1 在 Intel Mac 上通过 118 项自动化测试，跳过 6 项。两个快捷键按钮均经过模拟点击与按键测试。另在真实的 macOS 全局快捷键管理器中验证了注册、交换、拒绝重复、清空和重新注册。Intel 安装包解压后使用离线演示生成 48 帧。
- [Apple 芯片启动测试](https://github.com/JWM0203/MeetingCopilot/actions/runs/50115009416)从公开发布页下载 ZIP，在 macOS 15.8.3 上核对 SHA-256、临时签名、主程序和 Swift 库的架构，启动应用并检查了 48 帧离线演示，包括快捷键录入前后的画面变化。
- 以下音频、云服务和共享实测来自此前的原生预览版。此次快捷键更新使用离线演示，不需要访问原会议和密钥。
- 在麦克风尚未授权的独立测试中，程序读到一个输入设备和一个输出设备，麦克风授权状态保持不变。另在已授权系统音频的安装版中，静音状态下使用系统播放器播放合成问题，会议声音电平显示「检测到声音」，麦克风关闭。在同一安装版点击「云端流式 → 试转写」，百炼通过已保存的配置识别出内置短语“测试”。该按钮只发送内置样本。更新安装版后，原有会议记录完整保留，百炼再次识别出内置样本，文本与翻译设置中的 DeepSeek 连接测试也通过了。
- 独立 AppKit 测试覆盖窗口隐藏与恢复、圆角、磨砂快速关闭再开启、19 个系统图标及中英文、窗口显示和隐身状态的 8 种菜单组合。隐身开启时，在 UU 里左键点已运行的安装版 Dock 图标，顶部弹出恢复菜单，会议内容保持不可见。
- 设备实测使用一次 1.38 秒的低音量内置短语。系统通道收到 477 个音频包，麦克风收到 641 个，回声参考已接入。磨砂修复后在未播放声音的情况下复测，麦克风收到 642 个音频包，系统通道为零。两次麦克风电平都低于声音活动提示阈值。应用内两路本地检测都能启动和停止。以上电平测试没有保存、上传或转写声音。
- 使用内置语音对独立环境中的 Whisper Base 进行三项额外测试。经过麦克风处理的中文样本输出“測試”，系统通道的中文样本输出“测试”，中英文自动识别输出“Test”和“測試”。已在安装版中点击「本地 Whisper → 试转写」，界面显示“测试”。测试模型和 Python 环境不在 ZIP 中。
- 模拟音频测试中，稳定噪声下降 9.56 dB，轻声语音提高 8.77 dB，相比只启用降噪与自动增益，加入回声消除后模拟回声额外下降 60.22 dB。以上为固定样本结果，真实房间效果仍需验证。
- 构建时 Rust 1.95 编译器曾间歇性崩溃，降低并行度后完成构建。部分独立模型测试退出时，Python 资源跟踪器报告清理信号量的警告。
- 使用原生界面和虚构会议，在 UU 接收端观察了两轮隐身开关。打开时会议窗口和设置抽屉消失，关闭后恢复。三个受保护画面的普通绘图缓冲区均为零个彩色像素。云端实测后，在安装版打开盾牌，UU 接收端的转写、译文和回答均随窗口消失。系统弹窗仍然可见。此结果仅覆盖本次 UU 环境。
- 在调整设备列表和回答提示词前，安装版只开启「会议声音」，由外部播放器播放一条合成的英文发布风险问题。主界面先显示百炼流式转写，定稿后显示中文译文。暂停收音后点击该发言，右侧生成了中文回答。麦克风全程关闭。这次检查验证了系统默认输出到界面出字和手动提问的流程。首次回答把未经证实的进度当成了事实。调整手动和持续回答的提示词后，使用同一问题单独复测 DeepSeek，回复改为先确认依赖、测试和回滚准备情况。一次测试不能保证以后每条回复都准确，使用前请核实。
- 更新设备列表、回答提示词和 Dock 菜单后，在安装版新建会议，只开「会议声音」和实时翻译。通过默认播放设备播放同一条英文合成问题，百炼定稿与原句一致，中文译文保留了「下周五」和「前三大风险」。暂停收音后选择该发言，DeepSeek 建议核实测试与阻塞项、文档与客户沟通、回滚与值班安排。已在本地会议记录中核对原文、译文和回答。麦克风全程关闭。
- 独立测试应用在获得系统音频权限后，只从实际播放设备回采自身的中文合成语音。11 秒内收到 1,029 个音频包，峰值为 0.023923。百炼识别出明天下午三点开项目会的问题，DeepSeek 返回英文翻译和中文自动回答，全程未开麦克风。此前未取得可用声音的两次命令行测试未计入通过项。
- Apple 芯片 Mac 上的设备收音、在线转写和共享保护，以及长时间会议、真人说话、其他共享和录屏客户端、登录启动和分发安装仍需单独验收。
