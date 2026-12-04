//! Windows implementation over UI Automation (COM).
//!
//! UIA objects are not Send: create and use the monitor on one thread.

use super::{FieldSnapshot, TextMonitor, MAX_FIELD_CHARS};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, MAX_PATH};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::*;

pub struct UiaMonitor {
    uia: IUIAutomation,
    own_pid: i32,
}

impl UiaMonitor {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            // Ignore "already initialized" (S_FALSE / RPC_E_CHANGED_MODE).
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            Ok(Self { uia, own_pid: std::process::id() as i32 })
        }
    }

    unsafe fn read(&self) -> windows::core::Result<Option<FieldSnapshot>> {
        let el = self.uia.GetFocusedElement()?;
        let pid = el.CurrentProcessId()?;
        if pid == self.own_pid || el.CurrentIsPassword()?.as_bool() {
            return Ok(None);
        }

        let control = el.CurrentControlType()?;
        let editable_kind = control == UIA_EditControlTypeId || control == UIA_DocumentControlTypeId;

        // A writable ValuePattern means an input; a read-only one means page
        // or document content the user is only reading.
        let value: Option<IUIAutomationValuePattern> =
            el.GetCurrentPatternAs(UIA_ValuePatternId).ok();
        if let Some(vp) = &value {
            if vp.CurrentIsReadOnly()?.as_bool() {
                return Ok(None);
            }
        } else if !editable_kind {
            return Ok(None);
        }

        let text = match el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
            Ok(tp) => {
                let full = tp.DocumentRange()?.GetText(-1)?.to_string();
                if full.chars().count() <= MAX_FIELD_CHARS {
                    full
                } else {
                    match caret_paragraph(&tp)? {
                        Some(p) => p,
                        None => return Ok(None),
                    }
                }
            }
            Err(_) => match &value {
                Some(vp) => vp.CurrentValue()?.to_string(),
                None => return Ok(None),
            },
        };

        Ok(Some(FieldSnapshot { app: process_name(pid as u32), text }))
    }
}

impl TextMonitor for UiaMonitor {
    fn snapshot(&self) -> Option<FieldSnapshot> {
        unsafe { self.read().ok().flatten() }
    }
}

/// The paragraph that contains the caret (or the start of the selection).
unsafe fn caret_paragraph(tp: &IUIAutomationTextPattern) -> windows::core::Result<Option<String>> {
    let selection = tp.GetSelection()?;
    if selection.Length()? == 0 {
        return Ok(None);
    }
    let range = selection.GetElement(0)?;
    range.ExpandToEnclosingUnit(TextUnit_Paragraph)?;
    let text = range.GetText(MAX_FIELD_CHARS as i32)?.to_string();
    Ok(Some(text))
}

fn process_name(pid: u32) -> String {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; MAX_PATH as usize];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(handle);
        if ok.is_err() {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit('\\').next().unwrap_or_default().to_lowercase()
    }
}
