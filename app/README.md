# app/ · Tauri 2 托盘空壳（任务 71、73）

> **仅限构建与主管验收，禁止安装、裸跑和日常试用。** NSIS 安装包只供构建核对。
> release exe 只由主管按
> [任务 73 真机清单](../docs/tasks/73-single-instance.md#主管真机清单)在隔离环境运行。
> 单实例互斥量由应用自身持有。验证新版首实例时，须让 M0 验收脚本跳过代持，
> 否则新版会判定已有实例。互斥测试只用自建隔离进程。

新版工程根目录，与旧版 Python（`src/wm/`）并存到退役为止。本任务只交付
Windows 托盘空壳：启动后只有托盘图标和「退出」菜单，无控制台、不创建主窗口
或 WebView，只有托盘和框架内部消息窗口（主窗口配置 `create: false`，
前端只构建、留离线资产）。
热键、开机启动、窗口操作排期在 M1；旧 Profile 库只读
导入排期在 M3（能力 A）。

## 版本三处一致（0.4.0）

- `app/package.json`
- `app/src-tauri/Cargo.toml` 的 `[workspace.package].version`
- `app/src-tauri/tauri.conf.json`

旧版版本（`pyproject.toml`、`src/wm/__init__.py`）不在本任务范围，不改动。

## 工具链兼容与实测版本

- **Node.js：** 锁定依赖中以 jsdom 31 的 engines 最严，要求
  `^24.15.0 || ^22.22.2 || >=26.0.0`；实测 v24.15.0，npm 11.12.1（随 Node）。
- **Rust：** stable 工具链，MSRV 1.92——锁定 Tauri 2.13.0、tauri-build 2.8.0
  等包的 `rust-version` 下限均为 1.92（已用 `cargo metadata --locked` 核对
  全部锁定包，最高即 1.92）；实测 rustc/cargo 1.100.1。
- **工作目录：** npm 命令在 `app/` 执行，cargo 命令在 `app/src-tauri/`
  执行，打包命令回到 `app/`。`package-lock.json` 与 `Cargo.lock` 均已提交，
  检查命令一律带锁（`npm ci` / `--locked`）。

## 目录

```
app/
  package.json          前端依赖与脚本（lint/test/build/tauri）
  vite.config.js        root 指向 ui/，产物 ui/dist
  ui/tokens.ts          颜色/字号/间距令牌（禁止组件层写字面量）
  ui/src/               React + TypeScript 最小入口（不创建主窗口或 WebView，仅构建资产）
  src-tauri/            Cargo workspace
    src/main.rs         绑定层：启动互斥、托盘、中文退出菜单、注册确认和日志
    crates/wm-core/     纯逻辑：目录拼法、托盘注册确认状态机，可单测
    crates/wm-win/      Windows 适配：DPI 每显示器 V2、单实例守卫与原生提示
    icons/icon.ico      复用 scripts/assets/app.ico（副本）
    capabilities/       最小权限（前端不调 Tauri 命令，permissions 为空）
```

## 依赖说明

前端：`react`/`react-dom`（界面）、`vite` + `@vitejs/plugin-react`（构建）、
`typescript` 与 `@types/react`/`@types/react-dom`（类型）、
`@types/node`（开发期类型，仅供前端配置回归测试读取 Node 文件与路径，
不随运行时引入）、`eslint` + `typescript-eslint`（lint）、
`vitest` + `jsdom` + `@testing-library/react`（入口冒烟单测）、
`@tauri-apps/cli`（构建/打包）。未引入 `@tauri-apps/api`：空壳前端不调用
Tauri 命令，后续里程碑真要用事件/命令返回时再加。

Rust：`tauri`（`tray-icon` 功能，开托盘）为外壳；`windows` 0.58 开启
`Win32_UI_HiDpi`（DPI）、`Win32_System_Threading` 和 `Win32_Security`
（创建互斥量）、`Win32_UI_WindowsAndMessaging`（原生提示）。

## 新旧版单实例

入口首先设置每显示器 V2，再用 `CreateMutexW` 获取与旧版相同的会话内互斥量
`Local\AdaptiveWindowManager_SingleInstance`。如果已被持有，本次关闭多余句柄并
记录启动拒绝，显示「自适应窗口管理器已在运行（可能是另一版本）。」确认后以 0
退出。创建失败则记录 `CreateMutexW` 错误（含 HRESULT），以 1 退出。两种情况均
在构建 Tauri 前结束。首实例的守卫持有句柄至退出，通过 `run_return` 保留
退出回调、托盘清理和退出码，随后析构守卫。创建时未获得互斥量所有权，析构只关闭句柄。

## 退出生命周期

托盘菜单「退出」→ 记录 `exit requested via tray menu` → `app.exit(0)` →
`RunEvent::Exit` 回调记录 `exited` → 进程结束、托盘图标随进程移除。
托盘初始化失败（含缺少默认图标）时记录原因并以退出码 1 终止进程：
托盘是空壳唯一的退出入口，不允许留无入口的进程残留。

托盘「构建成功」不等于图标已注册：tray-icon 0.27 在 Windows 上
`Shell_NotifyIcon(NIM_ADD)` 失败（任务栏未就绪）时仍返回 Ok。所以构建后
只记 `tray built; awaiting registration confirmation`，再由后台线程每
250 ms 短查一次，判定逻辑在 wm-core 的 `TrayRegistrationWatch`：
查到才记 `tray ready: registration confirmed`；5 秒宽限到期仍查不到则记
失败并 `exit(1)`。后台线程不持有、不查找、不克隆、不析构任何托盘图标句柄
（Tauri 图标克隆涉及内层非原子引用计数，与主线程清理交错有风险）：它只
持有 AppHandle 与静态托盘 id，每次把“按 id 找图标并执行
`Shell_NotifyIconGetRect`”放进主线程闭包完成，只回传布尔结果；派发失败
或有限等待超时都按未确认计。后台检查不阻塞 UI 线程，用户先点菜单退出时
进程直接结束、不受影响。左键菜单已显式关闭
（`show_menu_on_left_click(false)`），菜单只由右键打开，左键点击不记日志。
主窗口 `create: false`：WebView 不再于 Ready 阶段先于 setup 创建而 panic
绕过日志；前端仍完整构建、资产留作离线资源，进入对应里程碑后，坞和舞台
窗口按迁移计划在启动时预热。

启动、托盘构建/确认/失败、初始化错误同样写日志。日志只追加到
`%LOCALAPPDATA%\AdaptiveWM\logs\adaptive-wm.log`，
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

## 后续里程碑才接管的功能

- **M1：** 全局热键（含冲突检测/迁移/重绑）、
  设置存储与开机自启、窗口枚举/身份与可见边框读写、撤销栈、提权窗口检测、
  逐窗口操作日志。
- **M3：** 旧 Profile 库只读导入与缓存（排期在能力 A，不在 M1）。

它们都还没进本空壳，看到托盘只有「退出」、右键菜单只有一项属预期。
