# 74 · 可见边框补偿纯几何

## 范围与接口

仅在 `wm-core::frame_geometry` 实现纯几何，不调用平台 API、不操作窗口、不做 DPI 换算、撤销或枚举。`Rect { x, y, width, height }` 与 `FrameMargins { left, top, right, bottom }` 各字段均为有符号 i32 物理像素。公开 `invisible_margins(outer: Rect, visible: Option<Rect>) -> Result<FrameMargins, GeometryError>` 和 `outer_for_visible(target: Rect, margins: FrameMargins) -> Result<Rect, GeometryError>`。与 Python 的 Rect、`_get_invisible_margins`、`_apply_window_rect` 一致；DWM 无结果使用零边距，有符号边距和负屏坐标不钳制。

矩形宽高必须为正，矩形右边和下边、输出字段和计算出的边距必须可表示为 i32；无效尺寸返回 `InvalidSize`，超界返回 `Overflow`。中间计算用 i64，补偿结果也须满足同样的矩形约束。此约束比 Python 无界整数更严格。

## 对拍与验证

先通过 `uv run python tests/test_frame_geometry_parity.py --export` 执行 `tests/test_winapi.py` 中普通阴影、高 DPI 非对称、DWM 失败三个原测试，提取 fake API 的输入及经原断言验证的输出到 `app/src-tauri/crates/wm-core/tests/fixtures/frame_geometry.json`；无用户数据。Python 测试加载同一 JSON，以旧版 fake API 和真实函数验证；Rust 测试读取同一 JSON 并验证两个函数。测试专用依赖使用锁文件已有的 serde_json，用于解析同一 JSON，运行时无依赖。另测负坐标、负边距、非正尺寸和 i32 边界及中间运算。

执行定向 `uv run pytest tests/test_frame_geometry_parity.py tests/test_winapi.py`、Ruff 检查；在 `app/` 执行 `npm ci`、`npm run lint`、`npm test`、`npm run build` 和 `npm run tauri -- build --bundles nsis`；在 `app/src-tauri/` 执行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`。全量 pytest 由主管串行执行。本任务严禁真实窗口操作；将来平台接入时另做隔离窗口真机验收。
