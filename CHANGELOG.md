# Changelog / 更新记录

## 0.3.2 · Integration candidate / 集成候选（未发布）

- Windows 和 macOS 原生版右上角新增爱心入口，内置原有支付宝、微信支付二维码，不联网、不弹出打赏请求。
- 「设置 → 其他 → 软件更新」可选择同时提醒 Beta；默认只检查正式版。测试版明确标注，始终由用户决定是否下载，不自动安装。
- 修复旧版 macOS CoreAudio 描述符初始化导致的启动崩溃，保持原音频设备范围。
- Added an offline author-support heart with Alipay and WeChat Pay codes, opt-in Beta update notifications (manual downloads only), and a macOS CoreAudio startup compatibility fix.
- 轻量 Native 安装包新增可选一键安装本地 ASR：默认 Fun-ASR-Nano／ModelScope，独立 Python、依赖与权重按需下载，支持已有缓存复用、取消、明确选择官方 Hugging Face 同权重镜像，以及内置语音离线验收。Nano 与 Paraformer 可共享推理环境；云端用户无需下载。
- The lightweight package now supports opt-in local ASR setup, independent Python/dependencies, verified cached weights, cancellation, explicitly selected publisher mirrors and offline sample verification. Cloud-only users do not download them. Nano and Paraformer can share one environment.

## 0.3.0 · Rust + Remote Control / 手机遥控

[Release / 下载](https://github.com/JWM0203/MeetingCopilot/releases/tag/native-v0.3.0) · [使用指南](docs/remote-control/README.zh-CN.md) · [Guide](docs/remote-control/README.md) · [Validation](docs/remote-control/VALIDATION.md)

### 简体中文

Windows 和 macOS 原生版加入 **Remote Control 手机遥控**。电脑运行 MeetingCopilot，手机用浏览器收音、看双语字幕、点选发言获得回答。无需另装手机 App。

- 在「设置 → 其他 → 连接浏览器 · 实验」选择「跨网 · 4G」或「局域网 · 手机」。扫码或复制一次性链接，核对两端的六位数字后在电脑确认。
- 默认只读。网页麦克风、提问和自动翻译分别开启。断线后原标签页可以短时重连，需手动恢复收音。切换会议或撤销授权后请重新配对。
- 跨网需要 OpenSSH 客户端，使用第三方 tunnl.gg 临时中继，手机免装证书。中继提供网页脚本并能看到临时地址和连接信息。请只在信任该服务时启用。局域网直连需要手机信任对应证书。桌面隐身不覆盖浏览器。
- API 密钥留在电脑。调用云端识别、翻译或回答时，服务商仍会接收所需音频或文字并可能计费。使用前请征得与会者许可。

### English

**Remote Control** brings live captions, translations, microphone input and suggested replies to a phone browser while MeetingCopilot runs on Windows or macOS. The browser controls currently use Chinese.

- In **Settings → More → Connect browser · Experimental**, choose **Internet** or **LAN · Phone**. Scan or copy the one-use link, compare all six digits and confirm on the desktop.
- Each tab starts read-only. Grant microphone, question and translation controls separately. The original tab can reconnect after a brief outage. Restart capture manually. Changing meetings or revoking access ends the session.
- Internet mode uses an OpenSSH client and a temporary tunnl.gg relay without installing a phone certificate. Only enable it if you trust the relay to serve the web app and see the temporary address and connection metadata. Direct LAN mode requires a certificate the phone trusts. Desktop capture protection does not extend to browser tabs.
- API keys stay on the computer. Cloud providers receive the audio or text needed for the requested tasks and may charge for use. Get the participants' consent.

## 0.3.0-rc.1 · Native desktop / 原生桌面版候选版本

### 简体中文

- 新增 Windows x64、macOS Intel 和 macOS Apple 芯片三种原生构建。Mac 需要 macOS 14.2 及以上。Apple 芯片版已在 [GitHub 托管的 arm64 Mac](https://github.com/JWM0203/MeetingCopilot/actions/runs/50115009416) 上启动并生成 48 帧离线演示。该平台的收音、云端转写和共享保护仍需实测。
- 主窗口支持双语转写、点选发言生成回答、持续回答、资料库、框选提问、透明度、磨砂和专注模式。四种语音识别方式统一放在「音频」。云端使用无需 Python，选用本地推理时另行配置环境与模型。
- 在「设置 → 其他」点键位并按组合键即可录入。按 Esc 取消，按退格键清除。保留原有配置，冲突时可重新录入。更换绑定保留托盘和菜单栏。
- 盾牌可立即切换保护。Windows 托盘和 Mac 菜单栏提供窗口操作。隐身时 Mac 用户可以点 Dock 图标打开恢复菜单。请先用测试内容检查共享接收端。
- Windows x64 包未签名。Mac 包使用临时签名，尚未公证。原生版和旧版 Electron 的配置、历史记录分开保存。请在换版前退出正在使用的原生客户端。

### English

- Native packages target Windows x64, Intel Macs and Apple silicon. macOS 14.2 or later is required. The public Apple silicon build [launched on a GitHub-hosted arm64 Mac](https://github.com/JWM0203/MeetingCopilot/actions/runs/50115009416) and rendered 48 offline frames. Audio, cloud transcription and capture protection still need testing on Apple silicon.
- The meeting view supports bilingual transcripts, suggested and continuous replies, document retrieval, region capture, opacity, blur and focus mode. Audio contains all four transcription modes. Cloud use requires no Python. Local inference requires its own environment and models.
- Click a binding under **Settings → More**, then press the keys. Esc cancels and Backspace clears a binding. Existing bindings remain readable. Registration conflicts preserve the previous shortcuts and changing bindings keeps the tray or menu bar available.
- Toggle the shield immediately. Use the Windows tray or Mac menu bar for window actions. On a protected Mac, click the Dock icon to open the recovery menu. Check sharing with sample content on the receiving device.
- Windows builds are unsigned. Mac builds have an ad hoc signature and await notarization. Native and Electron apps store settings and history separately. Quit the running native app before upgrading.

## 0.2.0-beta.3 — Unreleased / 未发布

- Each input now finishes its own ASR stream on stop, disconnect or device switch. The other input keeps transcribing. Diagnostics show per-input frame and result counts without audio or transcript content.
- 停止、断开或切换音频设备时，只结束对应通道的转写。另一路继续工作。诊断报告分别统计两路音频帧和识别结果，保留计数，不保存音频或转写内容。
- Configured cloud recognition starts on capture and releases its worker after 30 idle seconds once outstanding work has completed. Local engines retain warm startup.
- 云端识别配置完成后，开始采集时才启动转写进程。两路停止后空闲 30 秒且没有待处理的转写任务时，自动释放进程。本地引擎继续预热。
- Windows packages include ONNX Runtime binaries for the target architecture only. Packaging verifies the application archive and native files before building installers.
- Windows 安装包只携带与目标架构匹配的 ONNX 运行库。生成安装程序前会检查应用归档和本地推理文件。

- When an active audio track ends unexpectedly, MeetingCopilot clears that source’s active state and displays a prompt to restart it manually. It does not automatically reopen the microphone. Temporary mute is not treated as a disconnect.
- 采集音轨意外结束时，应用会更新对应音源的采集状态并提示手动重开，不会自动开启麦克风。临时静音不会被误报为断开。

## 0.2.0-beta.2 — 2026-11-02

[Published prerelease / 已发布预发布版本](https://github.com/JWM0203/MeetingCopilot/releases/tag/v0.2.0-beta.2). Unsigned Windows x64 installer and portable builds with SHA256 checksums; no macOS installer. / 提供未签名的 Windows x64 安装版、免安装版及 SHA256 校验文件；不提供 macOS 安装包。

### 贡献致谢 / Contributor acknowledgments

感谢 [@Lupine666](https://github.com/Lupine666) 在 [PR #3](https://github.com/JWM0203/MeetingCopilot/pull/3) 中贡献本地多文档 RAG、资料索引管理、每会话范围与回答引用。本版本在该贡献基础上进行了审查、修复和整合，并非原 PR 直接合并。感谢 [@rcdfrd](https://github.com/rcdfrd) 在 [PR #4](https://github.com/JWM0203/MeetingCopilot/pull/4) 中提出 DeepSeek thinking 控制与模型迁移的兼容性修复，本版本参考了该贡献；该 PR 未直接合并。

Thanks to [@Lupine666](https://github.com/Lupine666) for the local multi-document RAG, index management, per-session scope and answer references contributed in [PR #3](https://github.com/JWM0203/MeetingCopilot/pull/3). This release is based on that contribution with review, fixes and integration, not a direct merge of the original PR. Thanks also to [@rcdfrd](https://github.com/rcdfrd) for the DeepSeek thinking-control and model-migration compatibility fixes proposed in [PR #4](https://github.com/JWM0203/MeetingCopilot/pull/4), which informed this update; that PR was not directly merged.

### 新增

- 可选本地多文档 RAG 资料库：支持按会话选择资料范围、检索引用与索引管理，默认关闭。基于 [PR #3](https://github.com/JWM0203/MeetingCopilot/pull/3) 的贡献进行审查、修复和整合，不代表该 PR 已直接合并。
- 撤销最近一次会话删除；TXT 导出转录和回答，不包含导入的简历/JD 或隐藏备忘。
- 文本回答失败后可手动重试；超时有界，不自动重复重试已产生的部分回答。

### 改进

- 深浅主题统一为中性色玻璃界面，紧凑按钮与气泡；逐句翻译/回答按钮直接可见，窄窗口控制区支持换行。
- 保留面板背景透明度滑块和默认值 0.55，文字与按钮不随背景变淡，不修改原生整窗透明度。
- 悬浮提示在应用窗口内绘制，替代主界面的原生 title 提示，并保留可访问名称与键盘提示。
- 采集保护改为下次启动生效：分别显示当前状态、保存偏好与待生效状态；新用户/缺少设置默认开启，已有明确关闭选项保留。正常退出再打开才应用，隐藏到托盘不算退出；不自动重启或重建窗口。
- DeepSeek 官方端点使用 Flash 预设与显式非思考模式；旧预设迁移不改写第三方中转端点/模型名称。相关需求参考 [PR #4](https://github.com/JWM0203/MeetingCopilot/pull/4)，不表示该 PR 已合并。

### 修复

- RAG 五项审查问题：单次原子替换保存向量与元数据并校验完整性；单文件读取失败不终止整次扫描；先按会话范围过滤再取检索候选；初始化失败后重置工作进程以便重试；使用真实外部目录/文件软链接验证根目录边界。
- 采集启动失败时释放资源，合并重复启动，停止后忽略过期权限/音频工作线程结果；ASR 恢复后清除引擎警告，不遮蔽独立麦克风/采集错误。
- 翻译、文档导入和截图异步结果保留在发起会话，避免切换会话后写错位置。
- 浮动选区回答提交前重新校验当前选区；修复窗口边缘裁切、切换会话及清空后残留浮层。
- 保护设置保存失败时回滚偏好，不显示虚假保存成功；保护开启、请求开启未确认或状态未知时，抑制应用自己的“窗口已隐藏”系统通知。

### 限制

- 采集保护不保证所有录屏/共享方式不可见；框选截图仍有已知单帧/任务栏暴露限制。运行时保护切换问题未修复，以下次启动设置避开该路径；两个原生透明度刷新试验已撤回。
- RAG 启用后下载嵌入模型并占用本机资源；检索片段会发送给配置的模型服务商，可能增加费用。
- 自动化界面/打包测试不能替代真实音源、付费服务、Windows 11 或所有 macOS 录屏方式的验证。最终安装包与发布结果以对应提交的构建和 Release 附件为准。

### Added

- Optional local multi-document RAG, per-session document scope, source references and index management; OFF by default. Reviewed and repaired integration based on the contribution in [PR #3](https://github.com/JWM0203/MeetingCopilot/pull/3), not a claim that the PR was directly merged.
- Undo the latest session deletion; TXT export of transcripts and answers, excluding imported resume/JD material and hidden memo.
- Manual retry for failed text answers and bounded request timeouts; partially generated answers are not automatically retried.

### Improved

- Neutral light/dark glass styling, compact controls, directly visible per-line Translate/Answer actions and narrow-window wrapping.
- Panel-background transparency retains its slider and 0.55 default without fading text/controls or changing native whole-window opacity.
- In-window hover hints replace native title popups in the main interface, retaining accessible names and keyboard hints.
- Protection preferences apply on the next launch, with current state, saved preference and pending state shown separately. New/missing preferences default to ON; explicit OFF is preserved. Quit normally and reopen; tray hiding is not quitting. No automatic restart or window recreation.
- Official DeepSeek endpoints use the Flash preset with explicit non-thinking mode. Legacy migration preserves third-party relay endpoints/model names. Related requirements came from [PR #4](https://github.com/JWM0203/MeetingCopilot/pull/4); this does not claim it was merged.

### Fixed

- Five RAG review issues: atomic vector/metadata storage with integrity validation; per-file scan error isolation; scope filtering before candidate truncation; worker reset after initialization failure; real outside-root directory/file symlink regression coverage.
- Audio startup failure cleanup, duplicate-start coalescing and stale permission/worklet cancellation after Stop. Recovered ASR engine warnings clear without hiding independent microphone/capture errors.
- Translation, document-import and screenshot results stay with their originating session.
- Floating answers revalidate the live selection; toolbar clipping and stale popups after session switching/clearing are addressed.
- Failed protection-preference saves roll back rather than claim success. The app's own hidden-window OS notification is suppressed when protection is active, requested but unconfirmed, or unknown.

### Limitations

- Capture protection is not universal invisibility. Region selection retains a known one-frame/taskbar exposure limitation. Runtime toggling remains unresolved; next-launch preferences avoid that path. Two native-opacity refresh experiments were withdrawn.
- RAG downloads an embedding model and consumes local resources. Retrieved snippets go to the configured model provider and may add costs.
- Automated UI/package checks do not establish physical-audio, paid-provider, Windows 11 or all macOS recording compatibility. Final installer/release status depends on the exact commit's build results and Release assets.
