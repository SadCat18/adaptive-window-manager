//! 两项选择都只在本次运行生效，不修改自动适配授权。
use super::{send, text, STATUS};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        Graphics::Gdi::HFONT,
        UI::WindowsAndMessaging::*,
    },
};

pub const LESS_RESIZE: i32 = 210;
pub const CHECK_MINIMUM: i32 = 211;

pub(super) fn setup(
    child: impl Fn(PCWSTR, &str, i32, [i32; 4], WINDOW_STYLE, HFONT) -> Result<(), &'static str>,
    body: HFONT,
) -> Result<(), &'static str> {
    let option = |text, id, bounds| {
        child(
            w!("BUTTON"),
            text,
            id,
            bounds,
            WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            body,
        )
    };
    option(
        "试调时少改宽高（仅本次运行）",
        LESS_RESIZE,
        [134, 108, 320, 36],
    )?;
    option(
        "缩小前向应用核对尺寸下限（仅本次，两项都选时试调可重算）",
        CHECK_MINIMUM,
        [28, 146, 584, 32],
    )
}

pub(super) unsafe fn checked(hwnd: HWND, id: i32) -> bool {
    SendDlgItemMessageW(hwnd, id, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1
}

pub(super) unsafe fn changed(hwnd: HWND, id: i32) {
    let check = checked(hwnd, CHECK_MINIMUM);
    let less = checked(hwnd, LESS_RESIZE);
    if id == CHECK_MINIMUM {
        send(|c| c.check_minimum(check));
    }
    let hint = if check && less {
        "试调建议低于下限时，重算一次，有改善才调整。自动适配遇到下限仍保留原样。"
    } else if check {
        "仅在要缩小时询问一次。低于应用下限或核对失败就不调。无法保证内容完整。"
    } else if less {
        "试调时尽量少改宽高。无法确认内容完整。自动适配不变。"
    } else if id == CHECK_MINIMUM {
        "已关闭尺寸下限核对。恢复按外框判断。"
    } else {
        "试调已恢复原建议。自动适配不变。"
    };
    text(hwnd, STATUS, hint);
}
