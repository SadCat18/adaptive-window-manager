//! 纯逻辑层（无平台依赖）。
//!
//! 只放与操作系统无关、可单测的决定：例如本机日志/调试目录的拼法。
//! 这样真实的 `%LOCALAPPDATA%` 解析留给绑定层，纯函数本身不读环境、不写盘。

use std::path::{Path, PathBuf};

/// 应用在本机数据目录下的根目录名（与旧版一致，便于并存时认出同一产品）。
pub const APP_NAME: &str = "AdaptiveWM";

/// 日志目录：`<local_app_data>/AdaptiveWM/logs`。
/// 规则要求日志只写本机该目录，禁止存标题/截图/密钥。
pub fn log_dir(local_app_data: &Path) -> PathBuf {
    local_app_data.join(APP_NAME).join("logs")
}

/// 调试图目录：`<local_app_data>/AdaptiveWM/debug`（空壳阶段不写图，仅约定路径）。
pub fn debug_dir(local_app_data: &Path) -> PathBuf {
    local_app_data.join(APP_NAME).join("debug")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_dir_拼在应用目录下() {
        let base = Path::new(r"C:\Users\example\AppData\Local");
        assert_eq!(
            log_dir(base),
            Path::new(r"C:\Users\example\AppData\Local\AdaptiveWM\logs")
        );
    }

    #[test]
    fn debug_dir_拼在应用目录下() {
        let base = Path::new(r"D:\Data\Local");
        assert_eq!(
            debug_dir(base),
            Path::new(r"D:\Data\Local\AdaptiveWM\debug")
        );
    }
}
