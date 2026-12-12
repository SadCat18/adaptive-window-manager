use std::os::windows::io::{FromRawHandle, OwnedHandle};

use windows::core::{w, Error, Result, HSTRING};
use windows::Win32::Foundation::{GetLastError, SetLastError, ERROR_ALREADY_EXISTS, ERROR_SUCCESS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};

// 旧版 src/wm/app.py 使用同一名称，Local 前缀将互斥范围限制在当前 Windows 会话。
const MUTEX_NAME: &str = r"Local\AdaptiveWindowManager_SingleInstance";

/// 只靠命名对象的句柄寿命互斥，线程不获取互斥量所有权。
pub struct SingleInstanceGuard {
    _handle: OwnedHandle,
}

impl SingleInstanceGuard {
    /// 新建成功返回守卫，已存在返回 None，其他情况保留 Win32 错误。
    pub fn acquire() -> Result<Option<Self>> {
        Self::acquire_named(MUTEX_NAME)
    }

    fn acquire_named(name: &str) -> Result<Option<Self>> {
        let name = HSTRING::from(name);
        // 失败时 windows 绑定立即取错误。成功时也要紧接着读取，以区分新建和打开。
        let (handle, last_error) = unsafe {
            SetLastError(ERROR_SUCCESS);
            let handle = CreateMutexW(None, false, &name)?;
            (handle, GetLastError())
        };
        // 句柄有效且由本次调用独占管理。OwnedHandle 析构时调用 CloseHandle。
        let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
        if last_error == ERROR_ALREADY_EXISTS {
            drop(handle);
            return Ok(None);
        }
        Ok(Some(Self { _handle: handle }))
    }
}

/// 在重复启动的进程内显示提示，无需访问已有进程或初始化 Tauri。
pub fn show_running_instance_notice() -> Result<()> {
    let result = unsafe {
        MessageBoxW(
            None,
            w!("自适应窗口管理器已在运行（可能是另一版本）。"),
            w!("自适应窗口管理器"),
            MB_OK | MB_ICONINFORMATION,
        )
    };
    if result.0 == 0 {
        return Err(Error::from_win32());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Barrier;
    use windows::core::HRESULT;
    use windows::Win32::Foundation::ERROR_INVALID_HANDLE;
    use windows::Win32::System::Threading::CreateEventW;

    fn unique_name() -> String {
        static NEXT_NAME: AtomicUsize = AtomicUsize::new(0);
        format!(
            r"Local\AdaptiveWM_Test_{}_{}",
            std::process::id(),
            NEXT_NAME.fetch_add(1, Ordering::Relaxed)
        )
    }

    #[test]
    fn duplicate_closes_its_handle_and_first_drop_allows_reacquiring() {
        let name = unique_name();
        // 上次调用留下的 183 不能把新建的互斥量误判为重复启动。
        unsafe { SetLastError(ERROR_ALREADY_EXISTS) };
        let first = SingleInstanceGuard::acquire_named(&name)
            .unwrap()
            .expect("首个实例必须获取成功");
        assert!(SingleInstanceGuard::acquire_named(&name).unwrap().is_none());

        drop(first);
        assert!(SingleInstanceGuard::acquire_named(&name).unwrap().is_some());
    }

    #[test]
    fn same_name_event_is_an_api_error_and_allows_reacquiring_after_close() {
        let name = unique_name();
        let event = unsafe {
            let handle = CreateEventW(None, false, false, &HSTRING::from(&name)).unwrap();
            OwnedHandle::from_raw_handle(handle.0)
        };
        let result = SingleInstanceGuard::acquire_named(&name);
        assert!(matches!(
            result,
            Err(error) if error.code() == HRESULT::from_win32(ERROR_INVALID_HANDLE.0)
        ));

        drop(event);
        assert!(SingleInstanceGuard::acquire_named(&name).unwrap().is_some());
    }

    #[test]
    fn simultaneous_attempts_have_one_winner() {
        const CONTENDERS: usize = 8;
        let name = unique_name();
        let barrier = Barrier::new(CONTENDERS);

        let winners = std::thread::scope(|scope| {
            let attempts: Vec<_> = (0..CONTENDERS)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        let result = SingleInstanceGuard::acquire_named(&name);
                        // 等所有竞争者拿到结果后再允许首实例释放句柄。
                        barrier.wait();
                        result.unwrap().is_some()
                    })
                })
                .collect();
            attempts
                .into_iter()
                .map(|attempt| attempt.join().unwrap())
                .filter(|&acquired| acquired)
                .count()
        });

        assert_eq!(winners, 1);
        assert!(SingleInstanceGuard::acquire_named(&name).unwrap().is_some());
    }
}
