//! Bring forward the desktop that owns this profile without forwarding a URL or command.
use crate::paths::AppPaths;
use anyhow::Result;

#[cfg(windows)]
pub use windows::{ACTIVATE, CLASS, instance_name, show_existing};

#[cfg(not(windows))]
pub fn show_existing(paths: &AppPaths, browser_setup: bool) -> Result<bool> {
    crate::store::Store::open(paths.clone())?.request_window_activation(browser_setup)?;
    Ok(true)
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::{
        collections::hash_map::DefaultHasher,
        ffi::OsString,
        hash::{Hash, Hasher},
        os::windows::{
            ffi::OsStringExt,
            io::{AsRawHandle, FromRawHandle, OwnedHandle},
        },
        path::PathBuf,
    };
    use windows_sys::Win32::{
        Foundation::HWND,
        System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW, WM_APP,
        },
    };

    // These also identify already-running desktops from earlier builds.
    pub const CLASS: &str = "IDM_EX.NotificationArea.v1";
    pub const ACTIVATE: u32 = WM_APP + 3;

    pub fn instance_name(paths: &AppPaths) -> Result<String> {
        let mut hash = DefaultHasher::new();
        std::fs::canonicalize(&paths.data)?
            .to_string_lossy()
            .to_lowercase()
            .hash(&mut hash);
        Ok(format!("IDM_EX.Tray.{:016x}", hash.finish()))
    }

    fn allow_matching_desktop(hwnd: HWND) {
        let mut pid = 0;
        if unsafe { GetWindowThreadProcessId(hwnd, &mut pid) } == 0 || pid == 0 {
            return;
        }
        let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if raw.is_null() {
            return;
        }
        // A matching window title alone cannot identify an executable. Keep the
        // handle alive until the foreground grant so the PID cannot be reused.
        let process = unsafe { OwnedHandle::from_raw_handle(raw) };
        let mut path = vec![0u16; 32768];
        let mut len = path.len() as u32;
        if unsafe {
            QueryFullProcessImageNameW(process.as_raw_handle(), 0, path.as_mut_ptr(), &mut len)
        } == 0
        {
            return;
        }
        let actual = PathBuf::from(OsString::from_wide(&path[..len as usize]));
        if let Ok(caller) = std::env::current_exe()
            && same_file::is_same_file(actual, caller.with_file_name("de.exe")).unwrap_or(false)
        {
            // Windows decides whether this user-initiated caller may delegate focus.
            unsafe { AllowSetForegroundWindow(pid) };
        }
    }

    pub fn show_existing(paths: &AppPaths, browser_setup: bool) -> Result<bool> {
        let class: Vec<u16> = CLASS.encode_utf16().chain(Some(0)).collect();
        let title: Vec<u16> = instance_name(paths)?
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let hwnd = unsafe { FindWindowW(class.as_ptr(), title.as_ptr()) };
        if hwnd.is_null() {
            return Ok(false);
        }
        allow_matching_desktop(hwnd);
        anyhow::ensure!(
            unsafe { PostMessageW(hwnd, ACTIVATE, usize::from(browser_setup), 0) } != 0,
            "Cannot show the running Download Engine window"
        );
        Ok(true)
    }
}
