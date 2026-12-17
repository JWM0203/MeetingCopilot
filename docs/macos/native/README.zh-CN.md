# macOS 原生版试用指南

这是 MeetingCopilot 的本地构建预览。现有 Electron 版可继续使用。原生版使用独立的配置与会议目录，首次启动会打开配置向导。没有预装密钥、Python 或模型权重。

![Mac 版会议窗口、语音识别设置与中英文切换](meeting.gif)

动图来自 Mac 应用的离线演示。对话和回答均为预置样本，背景由程序绘制。动图只展示交互和排版。

## 开始使用

1. 启动 MeetingCopilot.app。打开「设置 → 音频 → 输入设备」选择两路设备。系统声音来自所选播放设备，麦克风来自所选输入设备。使用默认设备时，切换耳机后请重新打开输入。
2. 测试电平时，分别播放一小段普通音频、对麦克风说一句话。macOS 可能分别请求麦克风和系统音频权限。麦克风回声消除也会用到系统播放参考。可以在「系统设置 → 隐私与安全性」里检查「麦克风」和「屏幕与系统音频录制」。授权后重新打开试听，如系统提示则退出后重开应用。
3. 在「音频 → 语音识别」选择云端流式、云端分段、本地流式或本地分段。云端需要对应服务的密钥。本地识别需要单独安装所选模型依赖并填写 Python 解释器的绝对路径。先用内置样本检查转写，再开启需要的输入。测试云端识别会向对应服务发送样本，可能计费。
4. 「模型」页配置文字回答、翻译和视觉服务。Mac 不会从 Windows 复制密钥或历史。启动检查更新默认关闭，启用后只匹配当前 Mac 架构的原生包。
5. 菜单栏声波图标可显示或隐藏主窗口、前往设置或音频、退出。默认全局快捷键为 `Control + Option + B`（显示或隐藏）和 `Control + Option + S`（框选）。应用内用 `Command + ,` 打开设置。

## 共享与数据

眼睛图标会将整个窗口隐藏，无法让你自己持续可见的窗口在所有录屏软件中消失。共享时请只选目标窗口，并验证接收端的实际画面。参见 [Apple 的窗口共享说明](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum/none)和[系统音频权限说明](https://developer.apple.com/documentation/coreaudio/capturing-system-audio-with-core-audio-taps)。

原生版数据在 `~/Library/Application Support/MeetingCopilotNative/`。设置和资料索引使用 AES-GCM 加密，密钥存于登录钥匙串。会议记录保存在本地 `sessions.json`，为明文。请勿公开上传整个目录。

## 从源码构建

需要 macOS 14.2 或以上、带有兼容 SDK 的 Apple Command Line Tools 和 Rust。已验证环境为 Intel Mac、macOS 15.4、SDK 15.5 和 Rust 1.95.0。在仓库根目录运行以下命令。

```bash
cd native
export MACOSX_DEPLOYMENT_TARGET=14.2
cargo test -j 2 --release --locked
bash build-macos.sh
```

程序将当前架构的应用、ZIP 和 SHA-256 写入 `release/native/` 的独立子目录。使用 `codesign --verify --deep --strict MeetingCopilot.app` 检查本地构建。应用只使用临时签名，尚未完成 Developer ID 签名和 Apple 公证。若系统阻止下载包，请使用本机源码构建，不必关闭系统安全设置。

## 复现界面测试

在 Mac 桌面登录后，从 `native` 目录运行。测试会短时创建空窗口和菜单栏图标，不读取会议或设备音频。把测试拼接在桥接文件之后，可以直接检查私有的窗口和菜单状态。

```bash
work="$(mktemp -d)"
cat macos/Bridge.swift tests/mac-surface.swift > "$work/main.swift"
xcrun swiftc -swift-version 5 -target "$(uname -m)-apple-macosx14.2" "$work/main.swift" macos/Audio.swift -o "$work/test-ui"
"$work/test-ui"
```

已安装到用户应用目录时，可用 `open -n -W ~/Applications/MeetingCopilot.app --args --demo --record "$work/frames"` 输出 41 张离线界面图。真实设备测试请使用「音频」页试听。远程操作时，确认所选输入确实能收到说话声，远程电脑的麦克风不一定会传给 Mac。

## 验证范围

- 在 Intel Mac 上自动化测试通过 109 项，跳过 6 项。已验证 ZIP 解压并校验、应用独立启动、主窗口和菜单栏创建、41 帧离线演示输出。Windows 回归测试通过 118 项，跳过 10 项。
- 独立 AppKit 测试覆盖窗口隐藏与恢复、圆角、磨砂快速关闭再开启、中英文菜单操作和 19 个系统图标。
- 设备实测使用一次 1.38 秒的低音量内置短语。系统通道收到 477 个音频包，麦克风收到 641 个，回声参考已接入。磨砂修复后在未播放声音的情况下复测，麦克风收到 642 个音频包，系统通道为零。两次麦克风电平都低于声音活动提示阈值。应用内两路本地检测都能启动和停止。设备测试不保存或上传声音，不调用识别模型。
- 使用内置语音对独立环境中的 Whisper Base 进行三项额外测试。经过麦克风处理的中文样本输出“測試”，系统通道的中文样本输出“测试”，中英文自动识别输出“Test”和“測試”。已在安装版中点击「本地 Whisper → 试转写」，界面显示“测试”。测试模型和 Python 环境不在 ZIP 中。
- 模拟音频测试中，稳定噪声下降 9.56 dB，轻声语音提高 8.77 dB，相比只启用降噪与自动增益，加入回声消除后模拟回声额外下降 60.22 dB。以上为固定样本结果，真实房间效果仍需验证。
- 构建时 Rust 1.95 编译器曾间歇性崩溃，降低并行度后完成构建。部分独立模型测试退出时，Python 资源跟踪器报告清理信号量的警告。
- Apple Silicon、长时间会议、真人说话到界面出字、云端识别、共享接收端、登录启动和分发安装仍需单独验收。
