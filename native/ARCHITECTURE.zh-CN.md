# MeetingCopilot Windows 原生重建对照

**建议的发布目标是 Rust 桌面端，按需加载本地推理环境。** 云端用户只需 Windows 应用和自行配置的服务。Windows 主程序不依赖 Electron、WebView、Node 或常驻的 Python 进程。本地 FunASR、Paraformer、MOSS 和 Whisper 需要相应的模型文件与推理运行库。macOS 暂时沿用现有 Electron 版本。

这是设计和验收范围。当前进展见[逐项功能核对](../docs/windows/native/PARITY.zh-CN.md)、[本机验证记录](../docs/windows/native/VALIDATION.md)与[网页和原生窗口对照](../docs/windows/native/comparison.png)。表中目标需要分别验收。

## 结构变化

| 现有 Windows 版 | 新 Windows 版目标 | 要保留的行为 |
|---|---|---|
| Chromium 中的 React 页面 | Rust 原生窗口，窗口内绘制控件 | [定稿界面](../docs/prototypes/meeting-desk/index.html)、可调透明度、专注模式、中英文、紧凑窗口 |
| 主进程、预加载脚本和消息桥 | 进程内带类型的事件，耗时操作交给后台任务 | 录音和推理不会卡住界面，关闭时清理子进程 |
| Web Audio 和浏览器采集接口 | Windows WASAPI 回环与麦克风两路采集，麦克风在 Rust 中消回声、降噪和自动增益 | 16 kHz 单声道，独立停止，断开时收尾，不自动重开麦克风 |
| Electron 窗口保护与托盘 | Windows 窗口 API、应用内菜单和提示 | 当前保护读回、下次启动偏好、保存失败回滚、显隐热键和托盘 |
| Node 识别、回答、资料库逻辑 | Rust 网络客户端、会话和检索，模型独立运行 | 语言、历史、摘要、引用、取消、失败重试和跨会话隔离 |
| Electron 打包 | Windows x64 独立分发 | 安装、升级、卸载、便携版、中文路径和启动检查 |

### 收音与转写

播放键、空格和托盘共用启动设置，默认仅采集会议声音。选择「会议声音和麦克风」后，两路分别采集、识别和标记说话人。麦克风开关保持独立。系统回环与消回声参考共用选定的播放设备，参考音频只在本机处理。更换识别服务不会自动重新开麦。

麦克风、回环和识别引擎分别工作。停止时先释放设备，已有声音可在内存中等待本地模型就绪，最长额外等待 75 秒，随后处理尾句。播放设备停止回调时补入限量静音并持续读取服务端响应。试转写只向识别器提供内置样本，要求收到最终文字，不进入会话或触发回答。

### 用户实际需要安装什么

- **云端流式**走 WebSocket，支持百炼的 fun-asr-realtime、paraformer-realtime-v2 和兼容地址。
- **云端分段**发送分段 WAV，支持 MiMo mimo-v2.5-asr 和兼容服务。两种云端配置分开，语音、文本、视觉各有单独的凭据。
- **本地实时**保留 Fun-ASR-Nano、中文 Paraformer 流式和实验性 MOSS-Transcribe。只启动所选模型，已有外部进程不由应用关闭。
- **本地 Whisper**保留 large-v3-turbo 的离线选项，验证准确率、推理硬件、模型缓存与回落提示。切回本地不得读取或发送云端识别密钥。
- 选用本地语音识别只决定音频处理路径。发起云端回答、翻译、截图或启用文档检索时仍需分别确认数据流向。

## 必须验收的行为

1. **共享隐私**。用户复现的是共享画面中主窗口消失、悬停说明单独出现。使用无敏感内容的标记，保护关闭时先证明录制能捕获目标。开启保护并完全重启后，分别在接收端和录制回放核对主窗、鼠标停留、键盘焦点、下拉菜单、设置、弹出说明、截图区域、隐藏与重新呼出。测试多屏、缩放、浏览器窗口共享和桌面共享。状态读回和本机截图均不能代替接收端验收。系统文件框、输入法、托盘、鼠标和会议软件自身提示须单列边界。
2. **浏览器并用**。浏览器会议持续收音期间开关两路输入，检查默认设备变化、蓝牙和 USB 拔插。全局快捷键必须可配置且冲突可见。普通字母快捷键仅在主窗有焦点且没有编辑时启用。记录浏览器、会议客户端版本与复现步骤，不预设冲突根因。
3. **转写**。保留双路区分、临时句、最终句、延迟统计、翻译、片段合并、滚动回看、精确选词与跨句提问。切设备不串流，停止后保留末句，冷启动不丢首句。
4. **回答**。逐句、持续、自由追问、翻译、框选截图，多模态独立模型和代理。持续回答只由对方的问题触发。校验历史、预热、摘要、流式更新、取消、错误及手动重试。截图不自动重发。
5. **资料和会话**。简历和岗位说明两个独立槽，TXT、MD、DOCX、PDF，本地资料库可关闭、重建、按会话选范围并查看来源。延迟返回不串会话。导出只含可见问答与转写，删除可撤销。旧档在副本上迁移验证，测试失败与回退，原档保持可用。
6. **配置与分发**。首启向导、测试连接、密钥存储、诊断脱敏、开机启动、托盘、帮助和双语文档。原生版本独立数据目录。对比同机冷启动、半小时 CPU、内存、首字和末句延迟、安装包与解包大小。没有实测的数据不做性能承诺。

## Git 与更新顺序

- 主线 `8989e0e` 保持原样。第一阶段修复 `78f4b97` 在 `codex/phase1-baseline`，原型 `704b1a8` 在 `codex/meeting-desk-ui`，ASR 视图补充为 `94cd0ec`。
- 原生开发只在 `codex/windows-native`。按功能分提交，保持旧版可构建。迁移验证、测试记录、实际界面动图和双语 README 随候选版本交付。
- 旧版稳定下载链接在验证完成前保持原样。发布前分别核对安装、升级、回退、真实设备、共享接收端和各模型结果。Windows 通过后再单独安排 macOS 原生重建。

## 参考

Windows 的窗口保护按顶层窗口生效，不能保证所有采集路径都能排除窗口。Electron 已调用同一 Windows 接口，换语言本身不会消除提示泄露。详见 [Windows 窗口显示保护](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity)、[Electron 窗口保护](https://www.electronjs.org/docs/latest/api/browser-window#winsetcontentprotectionenable-macos-windows) 和 [已有回归记录](../docs/user/FEEDBACK_FIXES.md)。音频和快捷键分别参考 [WASAPI 回环](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording) 与 [Windows 热键](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey)。
