# AIAPIModelsSwitch

用 AIAPIModels 账号一次授权，统一配置 18 个兼容应用。浏览器授权时可以选择已有 API 密钥，首次没有密钥时可自动创建。

[官网下载与安装引导](https://www.aiapimodels.com/cc-switch) · [GitHub Releases](https://github.com/AIAPIModels/AIAPIModelsSwitch/releases) · [API 文档](https://www.aiapimodels.com/docs)

## 安装与登录

- macOS 12+ 在「关于本机」查看芯片，Apple Silicon 选择 ARM64，Intel 选择 x64。解压后将应用移入「应用程序」。本版本未通过 Apple 公证。若首次启动受阻，请核对来源与 SHA-256，再参考[首次打开说明](https://www.aiapimodels.com/cc-switch#mac)。
- Windows 10+ x64 使用 MSI。Linux x64 使用 DEB 或 RPM，需 WebKitGTK 4.1 和 OpenSSL 3。可用安装包见发布页。
- 本项目与 CC Switch 共用本地配置。请先备份配置并退出原版，Linux 的安装路径可能与原版冲突。
- 在任意应用页或设置页点右上角「登录 AIAPIModels」，在浏览器确认授权。客户端使用同一把密钥和各应用对应的接口。请重启已打开的工具。API 使用按账户费率计费。
- Claude Code 和 Codex 会自动切换到 AIAPIModels。检测到 Claude Desktop、Grok Build 或 Antigravity 时也会切换。
- Codex 旧会话报 401 时，先完全退出 Codex。在 Switch 的 Codex 页面选择 AIAPIModels，点「让旧会话跟随切换」→「备份并启用」。完成后再打开 Codex，以后切换服务商后也请重启 Codex。备份保存在本机 ~/.cc-switch/backups。续聊会把上下文发送给当前服务商，部分加密推理内容无法跨服务商读取。
- OpenCode、OpenClaw、Hermes、Pi、MiniMax Code、Kimi Code、DeepSeek Harness、Oh My Pi、Copilot CLI、WorkBuddy、CodeBuddy、ZCode、Qoder 支持多供应商。检测到这些应用后会写入 AIAPIModels 配置，在工具内选择对应模型即可使用。
- 其余未检测到的兼容应用只在 Switch 内准备好配置。升级旧版本或安装新工具后，点头像 →「重新授权 / 同步应用」。Gemini CLI 需要原生 Gemini 接口，暂不写入密钥。
- 点头像 →「退出登录」并确认，移除本机各应用的 AIAPIModels 登录配置，然后重启相关应用。官网会话和密钥保留。如有应用退出失败，请检查其默认模型、配置文件和写入权限后重试。
- 已移除手动添加、导入供应商和复制卡片的入口。已保存的供应商可以继续编辑和切换。登录生成的 AIAPIModels 卡片不能手动删除。
- 启动时或点击「设置 → 关于 → 检查更新」时，客户端只检查本仓库的最新正式 Release。发现新版后，点击版本按钮到对应发布页下载安装包。不会静默安装。

## 从源码构建

准备 Node.js 22、pnpm 10.12.3、Rust 1.95 以及 [Tauri 2 的平台依赖](https://v2.tauri.app/start/prerequisites/)。

```sh
pnpm install --frozen-lockfile
pnpm typecheck
pnpm exec vitest run tests/integration/App.test.tsx
pnpm dev
```

在对应系统中运行以下命令之一。打包示例和校验步骤见 [desktop.yml](.github/workflows/desktop.yml)。

```sh
pnpm tauri build --bundles app -- --locked
pnpm tauri build --bundles msi -- --locked
pnpm tauri build --bundles deb,rpm -- --locked
```

浏览器授权客户端见 [aiapimodels.rs](src-tauri/src/aiapimodels.rs)。回调仅监听本机随机端口，授权码通过官网兑换。请勿上传密钥、配置库或登录日志。

## 来源与许可

基于 [CC Switch 1e52315](https://github.com/farion1231/cc-switch/tree/1e523155c90254af5a221cfdfe56e29b015157d8) 的独立发行版，增加 AIAPIModels 登录、品牌资源及打包流程。保留原项目 [MIT 许可](LICENSE) 和作者署名。

Gemini 订阅查询的自动刷新是可选功能，需在运行环境提供匹配的 GEMINI_OAUTH_CLIENT_ID 与 GEMINI_OAUTH_CLIENT_SECRET。请勿提交凭据。Claude Code 和 Codex 不依赖此设置。
