# macOS 原生版试用指南

这是 MeetingCopilot 的本地构建预览。现有 Electron 版可继续使用。原生版使用独立的配置与会议目录，首次启动会打开配置向导。没有预装密钥、Python 或模型权重。

![Mac 版会议窗口、语音识别设置与中英文切换](meeting.gif)

动图来自 Mac 应用的离线演示。对话和回答均为预置样本，背景由程序绘制。动图只展示交互和排版。

## 开始使用

1. 启动 MeetingCopilot.app。打开「设置 → 音频 → 输入设备」选择两路设备。系统声音来自所选播放设备，麦克风来自所选输入设备。使用默认设备时，切换耳机后请重新打开输入。
2. 测试电平时，分别播放一小段普通音频、对麦克风说一句话。macOS 可能分别请求麦克风和系统音频权限。麦克风回声消除也会用到系统播放参考。可以在「系统设置 → 隐私与安全性」里检查「麦克风」和「屏幕与系统音频录制」。授权后重新打开试听，如系统提示则退出后重开应用。
3. 在「音频 → 语音识别」选择云端流式、云端分段、本地流式或本地分段。云端需要对应服务的密钥。本地识别需要单独安装所选模型依赖并填写 Python 解释器的绝对路径。先用内置样本检查转写，再开启需要的输入。测试云端识别会向对应服务发送样本，可能计费。
4. 在「模型」里配置文字和视觉服务。翻译和回答共用文字服务。使用 DeepSeek 时，翻译请求关闭思考。点击「实时转写」右侧的翻译图标可显示另一种语言，点击已定稿的发言可请求回答。需要自动回答时，开启「持续回答」。重启后需重新开启翻译和持续回答。应用不会自动读取 Windows 密钥或会议记录。
5. 菜单栏声波图标可显示或隐藏主窗口、前往设置或音频、退出。默认全局快捷键为 `Control + Option + B`（显示或隐藏）和 `Control + Option + S`（框选）。应用内用 `Command + ,` 打开设置。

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

程序将当前架构的应用、ZIP 和 SHA-256 写入 `release/native/` 的独立子目录。使用 `codesign --verify --deep --strict MeetingCopilot.app` 检查本地构建。应用只使用临时签名，尚未完成 Developer ID 签名和 Apple 公证。若系统阻止下载包，请使用本机源码构建，不必关闭系统安全设置。

## 复现界面测试

在 Mac 桌面登录后，从 `native` 目录运行。测试会短时创建空窗口和菜单栏图标，不读取会议或设备音频。把测试拼接在桥接文件之后，可以直接检查私有的窗口和菜单状态。

```bash
work="$(mktemp -d)"
cat macos/Bridge.swift tests/mac-surface.swift > "$work/main.swift"
xcrun swiftc -swift-version 5 -target "$(uname -m)-apple-macosx14.2" "$work/main.swift" macos/Audio.swift macos/Protection.swift -o "$work/test-ui"
"$work/test-ui"
```

已安装到用户应用目录时，可用 `open -n -W ~/Applications/MeetingCopilot.app --args --demo --record "$work/frames"` 输出 41 张离线界面图。真实设备测试请使用「音频」页试听。远程操作时，确认所选输入确实能收到说话声，远程电脑的麦克风不一定会传给 Mac。

### 隐身和语音链路复测

在 `native` 目录运行下列命令。需要已缓存的 Rust 依赖和 macOS 的 Tingting 语音。构建时合成短句，默认测试只用虚构会议检查六个画面，不播放语音，不收音，不调用云服务。

```bash
out="$(mktemp -d)"
bash tests/macos/build.sh "$out"
bash tests/macos/run.sh "$out"
```

开发测试程序与日常使用的程序分开。需要测试云端时，须同时指定 `MC_QA_PAID=fixture-only` 和 `--paid-audio`，通过私有管道传入服务配置。`player` 取测试播放器的混音，`device` 和 `mixdown` 只回采测试进程。三种路径都关闭麦克风，设备路径失败不会自动切换到混音。测试应用有独立的系统音频授权，可能产生服务费用。不要在命令行、仓库或截图中放密钥。

## 验证范围

- 在 Intel Mac 上自动化测试通过 111 项，跳过 6 项。已验证 ZIP 解压并校验、应用独立启动、主窗口和菜单栏创建、41 帧离线演示输出。Windows 回归测试通过 118 项，跳过 10 项。
- 独立 AppKit 测试覆盖窗口隐藏与恢复、圆角、磨砂快速关闭再开启、中英文菜单操作和 19 个系统图标。
- 设备实测使用一次 1.38 秒的低音量内置短语。系统通道收到 477 个音频包，麦克风收到 641 个，回声参考已接入。磨砂修复后在未播放声音的情况下复测，麦克风收到 642 个音频包，系统通道为零。两次麦克风电平都低于声音活动提示阈值。应用内两路本地检测都能启动和停止。设备测试不保存或上传声音，不调用识别模型。
- 使用内置语音对独立环境中的 Whisper Base 进行三项额外测试。经过麦克风处理的中文样本输出“測試”，系统通道的中文样本输出“测试”，中英文自动识别输出“Test”和“測試”。已在安装版中点击「本地 Whisper → 试转写」，界面显示“测试”。测试模型和 Python 环境不在 ZIP 中。
- 模拟音频测试中，稳定噪声下降 9.56 dB，轻声语音提高 8.77 dB，相比只启用降噪与自动增益，加入回声消除后模拟回声额外下降 60.22 dB。以上为固定样本结果，真实房间效果仍需验证。
- 构建时 Rust 1.95 编译器曾间歇性崩溃，降低并行度后完成构建。部分独立模型测试退出时，Python 资源跟踪器报告清理信号量的警告。
- 使用原生界面和虚构会议，在 UU 接收端观察了两轮隐身开关。打开时会议窗口和设置抽屉消失，关闭后恢复。三个受保护画面的普通绘图缓冲区均为零个彩色像素。系统弹窗仍然可见。此结果仅覆盖本次 UU 环境。
- 隔离测试播放器的合成中文和英文问题都经过真实百炼流式识别、DeepSeek 双向翻译和自动回答，未开启麦克风。另用命令行程序测试两种仅回采本进程的 Core Audio 路径，收到音频包但没有转写，其中一次峰值为零。当时输出设备已静音，不能据此判断原因。完整安装版从实际会议播放设备到出字仍待验证。
- Apple Silicon、长时间会议、真人说话、其他共享和录屏客户端、登录启动和分发安装仍需单独验收。
