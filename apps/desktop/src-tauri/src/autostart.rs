//! Starting Grammish with the computer, in the tray: the "Start with
//! Windows" setting. On Windows it is a value under the user's Run key,
//! pointing at this exe with `--minimized`; elsewhere it does nothing yet.

/// The flag the Run entry passes: the panel stays hidden, only the tray shows.
pub const MINIMIZED: &str = "--minimized";

/// True when this start came from the Run entry.
pub fn started_minimized() -> bool {
    std::env::args().any(|a| a == MINIMIZED)
}

/// Adds or removes the Run entry. Called at every start too, so the entry
/// follows the exe if it moved.
pub fn sync(on: bool) {
    if let Err(e) = imp::sync(on) {
        eprintln!("start with Windows: {e}");
    }
}

#[cfg(windows)]
mod imp {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ};

    const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const NAME: PCWSTR = w!("Grammish");

    pub fn sync(on: bool) -> Result<(), String> {
        let mut key = HKEY::default();
        let r = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN, Some(0), KEY_SET_VALUE, &mut key) };
        if r != ERROR_SUCCESS {
            return Err(format!("open Run key: {r:?}"));
        }
        let r = if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let command = format!("\"{}\" {}", exe.display(), super::MINIMIZED);
            let wide: Vec<u16> = command.encode_utf16().chain(Some(0)).collect();
            let bytes = unsafe { std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2) };
            unsafe { RegSetValueExW(key, NAME, Some(0), REG_SZ, Some(bytes)) }
        } else {
            match unsafe { RegDeleteValueW(key, NAME) } {
                ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
                r => r,
            }
        };
        unsafe {
            let _ = RegCloseKey(key);
        }
        if r == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("write Run value: {r:?}"))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn sync(_: bool) -> Result<(), String> {
        Ok(())
    }
}
