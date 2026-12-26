# AIAPIModelsSwitch

用 AIAPIModels 账号连接 Claude Code 和 Codex。浏览器授权时可以选择已有 API 密钥，首次没有密钥时可自动创建。

[官网下载与安装引导](https://www.aiapimodels.com/cc-switch) · [GitHub Releases](https://github.com/AIAPIModels/AIAPIModelsSwitch/releases) · [API 文档](https://www.aiapimodels.com/docs)

## 安装与登录

- macOS 12+ 在「关于本机」查看芯片，Apple Silicon 选择 ARM64，Intel 选择 x64。解压后将应用移入「应用程序」。本版本未通过 Apple 公证。若首次启动受阻，请核对来源与 SHA-256，再参考[首次打开说明](https://www.aiapimodels.com/cc-switch#mac)。
- Windows 10+ x64 使用 MSI。Linux x64 使用 DEB 或 RPM，需 WebKitGTK 4.1 和 OpenSSL 3。可用安装包见发布页。
- 本项目与 CC Switch 共用本地配置。请先备份配置并退出原版，Linux 的安装路径可能与原版冲突。
- 选择 Claude Code 或 Codex，在供应商页面点「登录 AIAPIModels」。在浏览器确认授权后，客户端将为 Claude Code 和 Codex 配置同一把密钥，并自动选中 AIAPIModels。请重启已打开的工具。API 使用按账户费率计费。
- 点右上角头像，选择「退出登录」并确认，即可移除本机 Claude Code 和 Codex 的 AIAPIModels 登录配置。当前使用该配置的工具切回官方登录，请重启对应工具。官网会话和密钥保留。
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
