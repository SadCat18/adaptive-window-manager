//! 只在智能托盘工作线程内同步询问一次，不缓存回复。
use super::{accepts, UNKNOWN};
use crate::{
    elevation::self_process_privilege, smart_tray::target::Target, window_snapshot::WindowFrame,
};
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT, WPARAM},
    UI::{HiDpi::*, WindowsAndMessaging::*},
};
use wm_core::{
    elevation::IntegrityLevel,
    frame_geometry::{outer_for_visible, Rect},
};

// 留出写前复核时间，不延长已有的新窗口等待期限。
const LIMIT: Duration = Duration::from_millis(80);
const STALE: &str = "窗口、输入或显示状态有变化，未调整。";

pub fn display_matches(target: &Target) -> bool {
    let hwnd = HWND(target.raw as _);
    let mut affinity = 0;
    unsafe {
        GetWindowDisplayAffinity(hwnd, &mut affinity).is_ok()
            && affinity == 0
            && GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd))
                == DPI_AWARENESS_PER_MONITOR_AWARE
            && GetDpiForWindow(hwnd) == target.layout.dpi as u32
    }
}

fn metrics(dpi: u32) -> Result<MINMAXINFO, &'static str> {
    let pair = |x, y| unsafe {
        POINT {
            x: GetSystemMetricsForDpi(x, dpi),
            y: GetSystemMetricsForDpi(y, dpi),
        }
    };
    let seed = MINMAXINFO {
        ptMinTrackSize: pair(SM_CXMINTRACK, SM_CYMINTRACK),
        ptMaxTrackSize: pair(SM_CXMAXTRACK, SM_CYMAXTRACK),
        ptMaxSize: pair(SM_CXMAXIMIZED, SM_CYMAXIMIZED),
        ..Default::default()
    };
    if [seed.ptMinTrackSize, seed.ptMaxTrackSize, seed.ptMaxSize]
        .iter()
        .any(|p| p.x <= 0 || p.y <= 0)
    {
        return Err(UNKNOWN);
    }
    Ok(seed)
}

pub fn allows(
    target: &Target,
    goal: Rect,
    still_current: impl Fn() -> bool,
) -> Result<bool, &'static str> {
    let privilege = self_process_privilege().map_err(|_| UNKNOWN)?;
    if privilege.integrity != IntegrityLevel::MEDIUM || privilege.ui_access {
        return Err(UNKNOWN);
    }
    let WindowFrame::Current(frame) = target.snap.frame else {
        return Err(STALE);
    };
    // current 已核实 DWM 边框。与最终 SetWindowPos 使用同一换算，不能直接拿可见宽高比较。
    let outer = outer_for_visible(goal, frame.margins).map_err(|_| UNKNOWN)?;
    let dpi = target.layout.dpi as u32;
    let seed = metrics(dpi)?;
    let mut info = seed;
    let mut result = usize::MAX;
    if !still_current() {
        return Err(STALE);
    }
    if !display_matches(target) {
        return Err(UNKNOWN);
    }
    // 目标是其他进程的普通主窗，系统消息由 Windows 封送。超时只限制本端等待。
    let start = Instant::now();
    let sent = unsafe {
        SendMessageTimeoutW(
            HWND(target.raw as _),
            WM_GETMINMAXINFO,
            WPARAM(0),
            LPARAM(std::ptr::addr_of_mut!(info) as isize),
            SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
            LIMIT.as_millis() as u32,
            Some(&mut result),
        )
    };
    if sent.0 == 0 || start.elapsed() > LIMIT || result != 0 {
        return Err(UNKNOWN);
    }
    if !still_current() || !display_matches(target) || metrics(dpi)? != seed {
        return Err(STALE);
    }
    let axes = |p: POINT| [p.x, p.y];
    accepts(
        frame.outer,
        outer,
        axes(seed.ptMinTrackSize),
        axes(info.ptMinTrackSize),
        axes(info.ptMaxTrackSize),
    )
}
