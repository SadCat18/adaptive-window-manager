// 发布版禁止控制台窗口：Windows GUI 子系统生效，调试输出走本机日志文件。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::RunEvent;

/// 托盘“退出”菜单项 id，与菜单事件里比对的字符串保持一致。
const QUIT_MENU_ID: &str = "quit";
/// 日志文件名（只追加，不存窗口标题、内容或截图）。
const LOG_FILE_NAME: &str = "adaptive-wm.log";

/// 本机日志路径：`%LOCALAPPDATA%\AdaptiveWM\logs\adaptive-wm.log`。
/// 找不到 LOCALAPPDATA 时不写别处，直接跳过记录（规则：日志限本机该目录）。
fn log_file_path() -> Option<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    let mut path = wm_core::log_dir(&PathBuf::from(local_app_data));
    path.push(LOG_FILE_NAME);
    Some(path)
}

/// 追加一行带 Unix 秒时间戳的日志；目录不存在时创建。
/// 写日志失败不影响程序运行（空壳的日志只是排查线索，不是安全网）。
fn append_log(message: &str) {
    let Some(path) = log_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
    }
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(file, "[{seconds}] {message}");
    }
}

/// 建立托盘图标与中文退出菜单，并返回托盘句柄供后台确认注册。
/// 空壳只有“退出”一项：不接管热键、旧库、单实例、开机启动或任何窗口操作。
/// 注意：build 成功不等于图标已注册（tray-icon 0.27 在 NIM_ADD 失败时仍返回 Ok），
/// 真实注册须由后台确认线程用 TrayIcon::rect() 复核后才记就绪。
fn setup_tray(app: &tauri::App) -> Result<TrayIcon<tauri::Wry>, Box<dyn std::error::Error>> {
    let quit_item = MenuItem::with_id(app, QUIT_MENU_ID, "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&quit_item])?;

    let mut builder = TrayIconBuilder::with_id("adaptive-wm")
        .menu(&menu)
        .tooltip("自适应窗口管理器")
        // 显式关闭左键弹菜单：空壳左键不做事，菜单只由右键打开（默认左键也会弹，易误解）。
        .show_menu_on_left_click(false);
    // 图标复用打包时嵌入的应用图标（scripts/assets/app.ico 的副本，见 icons/icon.ico）。
    // 没有图标就等于没有托盘入口，空壳将无处退出，所以直接报错交由调用方终止进程。
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    } else {
        return Err("default window icon missing; tray would have no visible entry".into());
    }

    let tray = builder
        .on_menu_event(|app, event| {
            if event.id().as_ref() == QUIT_MENU_ID {
                append_log("exit requested via tray menu");
                // app.exit 立即走 Tauri 退出流程，RunEvent::Exit 里再记一行完成日志。
                app.exit(0);
            }
        })
        .build(app)?;
    Ok(tray)
}

/// 后台短期确认托盘图标真实注册：确认前绝不记「就绪」。
///
/// 在独立线程里每隔 TRAY_CONFIRM_INTERVAL 短查一次 `TrayIcon::rect()`。
/// 锁定源码（tauri 2.13）中 rect() 经 run_item_main_thread 派发到主线程执行
/// Shell_NotifyIconGetRect，查到（S_OK）才返回 Some——从后台线程调用安全，
/// 且每次调用由 Tauri 自己切回主线程，本线程只做短等待，不阻塞 UI 线程。
/// 状态判定全在 wm_core 的 TrayRegistrationWatch 纯逻辑里：
/// 查到 → 记就绪并结束；宽限到期仍查不到 → 记失败并 exit(1)；
/// 用户先从菜单退出时进程直接结束，本线程随进程终止，不影响正常退出。
fn spawn_tray_registration_watcher(
    tray: TrayIcon<tauri::Wry>,
    app_handle: tauri::AppHandle<tauri::Wry>,
) {
    std::thread::spawn(move || {
        let mut watch = wm_core::TrayRegistrationWatch::new(wm_core::TRAY_CONFIRM_TIMEOUT);
        let started = Instant::now();
        loop {
            std::thread::sleep(wm_core::TRAY_CONFIRM_INTERVAL);
            let registered = matches!(tray.rect(), Ok(Some(_)));
            match watch.observe(started.elapsed(), registered) {
                wm_core::TrayRegistrationState::Ready => {
                    append_log("tray ready: registration confirmed");
                    break;
                }
                wm_core::TrayRegistrationState::Failed => {
                    append_log("tray registration not confirmed within timeout; exiting");
                    app_handle.exit(1);
                    break;
                }
                wm_core::TrayRegistrationState::Pending => {}
            }
        }
    });
}

fn main() {
    // 入口第一件事：DPI 每显示器 V2（必须赶在任何窗口/WebView 创建之前）。
    let dpi_hresult = wm_win::ensure_per_monitor_v2_aware();
    append_log(&format!("starting (dpi_hresult={dpi_hresult})"));

    let app = match tauri::Builder::default()
        .setup(|app| {
            // 托盘是空壳唯一的退出入口：初始化失败必须终止进程，
            // 绝不让一个没有托盘、没有窗口的进程留下来无人能退。
            match setup_tray(app) {
                Ok(tray) => {
                    // 仅表示构建完成；真实注册待后台确认（见 spawn_tray_registration_watcher）。
                    append_log("tray built; awaiting registration confirmation");
                    spawn_tray_registration_watcher(tray, app.handle().clone());
                }
                Err(error) => {
                    append_log(&format!("tray init failed, exiting: {error}"));
                    app.handle().exit(1);
                }
            }
            Ok(())
        })
        .build(tauri::generate_context!())
    {
        Ok(app) => app,
        Err(error) => {
            append_log(&format!("init failed: {error}"));
            std::process::exit(1);
        }
    };

    app.run(|_app_handle, event| {
        if let RunEvent::Exit = event {
            append_log("exited");
        }
    });
}
