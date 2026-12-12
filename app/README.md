# app/ · Tauri 2 托盘空壳（任务 71）

新版工程根目录，与旧版 Python（`src/wm/`）并存到退役为止。本任务只交付
Windows 托盘空壳：启动后只有托盘图标和「退出」菜单，无控制台、无可见主窗。
热键、旧库导入、单实例、开机启动、窗口操作一律不在本任务，均留待 M1。

## 版本三处一致（0.4.0）

- `app/package.json`
- `app/src-tauri/Cargo.toml` 的 `[workspace.package].version`
- `app/src-tauri/tauri.conf.json`

旧版版本（`pyproject.toml`、`src/wm/__init__.py`）不在本任务范围，不改动。

## 目录

```
app/
  package.json          前端依赖与脚本（lint/test/build/tauri）
  vite.config.js        root 指向 ui/，产物 ui/dist
  ui/tokens.ts          颜色/字号/间距令牌（禁止组件层写字面量）
  ui/src/               React + TypeScript 最小入口（窗口默认不可见）
  src-tauri/            Cargo workspace
    src/main.rs         绑定层：托盘、中文退出菜单、日志、退出清理
    crates/wm-core/     纯逻辑：本机目录拼法等无平台决定，可单测
    crates/wm-win/      Windows 适配：DPI 每显示器 V2（其余后续里程碑进入）
    icons/icon.ico      复用 scripts/assets/app.ico（副本）
    capabilities/       最小权限（前端不调 Tauri 命令，permissions 为空）
```

## 依赖说明

前端：`react`/`react-dom`（界面）、`vite` + `@vitejs/plugin-react`（构建）、
`typescript` 与 `@types/react`/`@types/react-dom`（类型）、`eslint` + `typescript-eslint`（lint）、
`vitest` + `jsdom` + `@testing-library/react`（入口冒烟单测）、
`@tauri-apps/cli`（构建/打包）。未引入 `@tauri-apps/api`：空壳前端不调用
Tauri 命令，后续里程碑真要用事件/命令返回时再加。

Rust：`tauri`（`tray-icon` 功能，开托盘）为外壳；`windows` crate 只开
`Win32_UI_HiDpi` 一个功能组（设 DPI 上下文），其余 Win32 能力按里程碑
需要再开 feature，不预先全量引入。

## 退出生命周期

托盘菜单「退出」→ 记录 `exit requested via tray menu` → `app.exit(0)` →
`RunEvent::Exit` 回调记录 `exited` → 进程结束、托盘图标随进程移除。
托盘初始化失败（含缺少默认图标）时记录原因并以退出码 1 终止进程：
托盘是空壳唯一的退出入口，不允许留无入口的进程残留。
启动、托盘就绪、初始化失败（含具体错误）、左键点击忽略（空壳不显示主窗）
同样写日志。日志只追加到 `%LOCALAPPDATA%\AdaptiveWM\logs\adaptive-wm.log`，
一行带时间戳；不存窗口标题、内容、截图或密钥。找不到 `LOCALAPPDATA`
时宁可不写，也不写别处。调试图约定同根的 `debug/`（`wm-core::debug_dir`），
本任务不产生截图。

## 检查命令（在 `app/` 与 `app/src-tauri/` 分别执行）

```
npm ci
npm run lint
npm test
npm run build
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
npm run tauri -- build --bundles nsis
```

打包只生成 NSIS 安装包产物供核对，不签名、不发布、不安装。

## M1 才接管的功能

全局热键（含冲突检测/迁移/重绑）、单实例互斥、旧 Profile 库只读导入、
设置存储与开机自启、窗口枚举/身份与可见边框读写、撤销栈、提权窗口检测、
逐窗口操作日志。它们都还没进本空壳，看到托盘只有「退出」属预期。
