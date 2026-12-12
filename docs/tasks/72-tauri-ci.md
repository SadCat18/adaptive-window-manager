# 72 · Windows 新栈 CI 和打包检查

前置为 [71](71-tauri-shell.md) 已合入 main，主管核实锁文件、脚本和本机 NSIS 构建通过。分支 `feat/72-tauri-ci`。先读 AGENTS.md、docs/current/plan.md、迁移计划与现有工作流。

- 只改 .github/workflows/ 下的检查工作流。保留现有 Python CI、旧打包和发布流程。新增 Windows 检查覆盖 main PR、main push 和手动触发，至少自身变动和 app/ 变动不能漏跑。
- 使用只读 contents 权限、超时和并发取消，固定工具链来源并按锁文件装依赖。按 71 顺序运行 npm 和 Cargo 检查。NSIS 独立显示结果，在干净环境重建前端并确认安装包存在，无需签名密钥，不安装、不发布。
- 交叉审核触发条件、路径、工作目录、缓存失效、失败传播及权限。检查 YAML，按 71 复跑涉及的构建，附实际命令与结果。禁止为过检跳过失败步骤。
- [ ] PR 最新 SHA 上核对旧 CI、新检查和 NSIS 作业实际运行成功，附运行链接。无窗口行为变动。合入后主管核对 main 结果和 71 真机记录，M0 放行前不开 M1。
