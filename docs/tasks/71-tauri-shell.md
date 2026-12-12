# 71 · Windows 托盘空壳

先读 AGENTS.md、docs/current/plan.md 和 [迁移计划](../current/plan-v0.4-tauri.md) §2–6。本任务授权按新栈在 `feat/71-tauri-shell` 建工程，只改 `app/**`（含局部忽略规则）。与 Python 并存，不复制 spike 的 demo、探针或故障入口。

## 交付边界

- `app/package.json` 管理 React、TypeScript、Vite、Tauri 2 CLI、lint 和非交互单测，提交 npm 锁。前端放 ui/，只做最小可构建入口，颜色与字号统一在 tokens.ts。不得为测试虚构业务。
- `app/src-tauri/` 是 Cargo workspace，提交 Cargo.lock。绑定层负责启动、托盘、中文退出菜单及退出清理。crates/wm-core 为无平台依赖纯逻辑，crates/wm-win 为 Windows 适配层，按需加依赖。使用现有可再用的项目图标。发布构建无控制台、无空白窗口、无远程页面或多余权限。
- 工程初始版本三处一致，不改旧版版本。配置 NSIS 构建，禁止签名、发布、安装。记录启动、退出和初始化错误，日志限本机 %LOCALAPPDATA%\AdaptiveWM\logs\，调试图限 debug/，不存标题或截图。此次不接管热键、旧库、单实例、开机启动或其他窗口。
- 在 PR 解释依赖和退出生命周期，列出 M1 才接管的功能。先向主管报告未约定的依赖或超界需求。

## 验证与手动清单

在 app/ 执行 `npm ci`、`npm run lint`、`npm test`、`npm run build`，在 app/src-tauri/ 执行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`。回 app/ 执行 `npm run tauri -- build --bundles nsis`。报告实际测试数，零用例明确标出。失败附最小复现。

- [ ] 主管确认 M0 空壳仅限隔离验收，作为迁移计划 §4 的阶段例外，禁止裸跑或交付日常使用。内建单实例提示和退出按 §5 在 M1 实现。M0 由本机验收脚本在启动前原子创建旧版同名互斥量 `Local\AdaptiveWindowManager_SingleInstance`，已存在则提示并退出，创建失败或有其他实例则阻断上报，绝不结束旧版。脚本须持有句柄直至本轮进程退出，再在 finally 关闭句柄，防止旧版中途启动。第二个验收启动应被拒绝。每轮仅通过该脚本启动本次 Windows release exe，记录 PID 和时间，确认出现托盘、无可见主窗、无控制台。
- [ ] 通过托盘菜单正常退出，核对退出码、托盘移除、进程树无残留及日志。再启动并退出一次。强杀不能算通过。
- [ ] 保持已有窗口、旧版和用户数据不变。涉及夹具或性能测量按迁移计划持锁，主管按统一脚本记录里程碑内存。
- [ ] 回报提交 SHA、文件清单、每条命令结果、未验项，交独立复核后才提 PR。
