//! Windows implementation over UI Automation (COM).
//!
//! UIA objects are not Send: create and use the monitor on one thread.

use super::{occurrence_before, FieldSnapshot, Layout, Mark, Rect, Selection, TextMonitor, MAX_FIELD_CHARS, MAX_SELECTION_CHARS};
use windows::core::{BSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, MAX_PATH, POINT, RECT};
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::SafeArrayDestroy;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_DELETE,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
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

    /// The focused element when it is an editable, non-password field of
    /// another app, with its process id and value pattern.
    unsafe fn editable_focus(&self) -> windows::core::Result<Option<(IUIAutomationElement, i32, Option<IUIAutomationValuePattern>)>> {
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
        Ok(Some((el, pid, value)))
    }

    unsafe fn read(&self) -> windows::core::Result<Option<FieldSnapshot>> {
        let Some((el, pid, value)) = self.editable_focus()? else {
            return Ok(None);
        };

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

impl UiaMonitor {
    /// The focused field of another app, with the range that holds exactly
    /// `text`: the whole document, or the paragraph at the caret.
    unsafe fn field_with(&self, text: &str) -> windows::core::Result<Option<(IUIAutomationElement, IUIAutomationTextRange)>> {
        let el = self.uia.GetFocusedElement()?;
        if el.CurrentProcessId()? == self.own_pid || el.CurrentIsPassword()?.as_bool() {
            return Ok(None);
        }
        let Ok(tp) = el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) else {
            return Ok(None);
        };
        let doc = tp.DocumentRange()?;
        if doc.GetText(-1)?.to_string() == text {
            return Ok(Some((el, doc)));
        }
        let selection = tp.GetSelection()?;
        if selection.Length()? > 0 {
            let para = selection.GetElement(0)?;
            para.ExpandToEnclosingUnit(TextUnit_Paragraph)?;
            if para.GetText(-1)?.to_string() == text {
                return Ok(Some((el, para)));
            }
        }
        Ok(None)
    }

    /// The mark's words inside `base`: the k-th match of its text, where k is
    /// how often the same words appear earlier in the checked text.
    unsafe fn find_mark(base: &IUIAutomationTextRange, text: &str, mark: &Mark) -> windows::core::Result<Option<IUIAutomationTextRange>> {
        if mark.original.is_empty() {
            return Ok(None);
        }
        let needle = BSTR::from(mark.original.as_str());
        let k = occurrence_before(text, &mark.original, mark.start);
        let search = base.Clone()?;
        for i in 0..=k {
            let Ok(found) = search.FindText(&needle, false, false) else {
                return Ok(None);
            };
            if i == k {
                // FindText may match across formatting; only trust an exact hit.
                return Ok((found.GetText(-1)?.to_string() == mark.original).then_some(found));
            }
            search.MoveEndpointByRange(TextPatternRangeEndpoint_Start, &found, TextPatternRangeEndpoint_End)?;
        }
        Ok(None)
    }

    unsafe fn locate_inner(&self, text: &str, marks: &[Mark]) -> windows::core::Result<Option<Layout>> {
        let Some((el, base)) = self.field_with(text)? else {
            return Ok(None);
        };
        let field = to_rect(el.CurrentBoundingRectangle()?);
        let mut placed = Vec::new();
        for mark in marks {
            let Some(range) = Self::find_mark(&base, text, mark)? else { continue };
            let rects: Vec<Rect> = bounding_rects(&range)?.into_iter().filter_map(|r| r.clip(&field)).collect();
            if !rects.is_empty() {
                placed.push((mark.id, rects));
            }
        }
        Ok(Some(Layout { field, marks: placed }))
    }

    unsafe fn apply_inner(&self, text: &str, mark: &Mark, replacement: &str) -> Result<(), String> {
        let changed = || "The text changed. Grammish checks it again when you pause.".to_string();
        let (el, base) = self.field_with(text).map_err(|e| e.to_string())?.ok_or_else(changed)?;
        let range = Self::find_mark(&base, text, mark).map_err(|e| e.to_string())?.ok_or_else(changed)?;
        let _ = el.SetFocus();
        range.Select().map_err(|e| e.to_string())?;
        std::thread::sleep(std::time::Duration::from_millis(40));
        // Type only over the words we meant to select.
        let tp: IUIAutomationTextPattern = el.GetCurrentPatternAs(UIA_TextPatternId).map_err(|e| e.to_string())?;
        let selection = tp.GetSelection().map_err(|e| e.to_string())?;
        let selected = if selection.Length().map_err(|e| e.to_string())? > 0 {
            selection.GetElement(0).and_then(|r| r.GetText(-1)).map(|t| t.to_string()).unwrap_or_default()
        } else {
            String::new()
        };
        if selected != mark.original {
            return Err("Couldn’t select the words in this app. Use Copy instead.".into());
        }
        // SendInput types wherever the focus is: it must still be this field.
        let focused = self.uia.GetFocusedElement().map_err(|e| e.to_string())?;
        if !self.uia.CompareElements(&focused, &el).map_err(|e| e.to_string())?.as_bool() {
            return Err("The focus moved to another field, so nothing was typed.".into());
        }
        type_over_selection(replacement)
    }
}

impl UiaMonitor {
    /// The field's first selected range and its text, when something is selected.
    unsafe fn selected(&self) -> windows::core::Result<Option<(IUIAutomationElement, i32, IUIAutomationTextRange, String)>> {
        let Some((el, pid, _)) = self.editable_focus()? else {
            return Ok(None);
        };
        let Ok(tp) = el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) else {
            return Ok(None);
        };
        let selection = tp.GetSelection()?;
        if selection.Length()? == 0 {
            return Ok(None);
        }
        let range = selection.GetElement(0)?;
        let text = range.GetText(MAX_SELECTION_CHARS as i32 + 1)?.to_string();
        Ok(Some((el, pid, range, text)))
    }

    unsafe fn selection_inner(&self) -> windows::core::Result<Option<Selection>> {
        let Some((el, pid, range, text)) = self.selected()? else {
            return Ok(None);
        };
        if text.trim().is_empty() || text.chars().count() > MAX_SELECTION_CHARS || !text.chars().any(char::is_alphabetic) {
            return Ok(None);
        }
        let field = to_rect(el.CurrentBoundingRectangle()?);
        let rects: Vec<Rect> = bounding_rects(&range)?.into_iter().filter_map(|r| r.clip(&field)).collect();
        if rects.is_empty() {
            return Ok(None);
        }
        Ok(Some(Selection { app: process_name(pid as u32), text, rects }))
    }

    unsafe fn replace_selection_inner(&self, original: &str, replacement: &str) -> Result<(), String> {
        let (el, _, _, text) = self
            .selected()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "The selection is gone. Select the text again.".to_string())?;
        if text != original {
            return Err("The selection changed. Select the text again.".into());
        }
        // SendInput types wherever the focus is: it must still be this field.
        let focused = self.uia.GetFocusedElement().map_err(|e| e.to_string())?;
        if !self.uia.CompareElements(&focused, &el).map_err(|e| e.to_string())?.as_bool() {
            return Err("The focus moved to another field, so nothing was typed.".into());
        }
        type_over_selection(replacement)
    }
}

impl UiaMonitor {
    unsafe fn focus_id_inner(&self) -> windows::core::Result<Option<(Vec<i32>, String)>> {
        let Some((el, pid, _)) = self.editable_focus()? else {
            return Ok(None);
        };
        Ok(Some((runtime_id(&el)?, process_name(pid as u32))))
    }

    unsafe fn type_at_caret_inner(&self, focus: &[i32], text: &str) -> Result<(), String> {
        let el = self.uia.GetFocusedElement().map_err(|e| e.to_string())?;
        if runtime_id(&el).map_err(|e| e.to_string())? != focus {
            return Err("The focus moved to another field, so nothing was typed.".into());
        }
        type_over_selection(text)
    }
}

impl TextMonitor for UiaMonitor {
    fn snapshot(&self) -> Option<FieldSnapshot> {
        unsafe { self.read().ok().flatten() }
    }

    fn locate(&self, text: &str, marks: &[Mark]) -> Option<Layout> {
        unsafe { self.locate_inner(text, marks).ok().flatten() }
    }

    fn apply(&self, text: &str, mark: &Mark, replacement: &str) -> Result<(), String> {
        unsafe { self.apply_inner(text, mark, replacement) }
    }

    fn selection(&self) -> Option<Selection> {
        unsafe { self.selection_inner().ok().flatten() }
    }

    fn replace_selection(&self, original: &str, replacement: &str) -> Result<(), String> {
        unsafe { self.replace_selection_inner(original, replacement) }
    }

    fn cursor(&self) -> Option<(i32, i32)> {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p).ok()? };
        Some((p.x, p.y))
    }

    fn focus_id(&self) -> Option<(Vec<i32>, String)> {
        unsafe { self.focus_id_inner().ok().flatten() }
    }

    fn type_at_caret(&self, focus: &[i32], text: &str) -> Result<(), String> {
        if text.is_empty() {
            return Ok(());
        }
        unsafe { self.type_at_caret_inner(focus, text) }
    }
}

/// UI Automation's id for an element, stable while it exists.
unsafe fn runtime_id(el: &IUIAutomationElement) -> windows::core::Result<Vec<i32>> {
    let sa: *mut SAFEARRAY = el.GetRuntimeId()?;
    if sa.is_null() {
        return Ok(Vec::new());
    }
    let n = (*sa).rgsabound[0].cElements as usize;
    let data = (*sa).pvData as *const i32;
    let out = if data.is_null() { Vec::new() } else { std::slice::from_raw_parts(data, n).to_vec() };
    let _ = SafeArrayDestroy(sa);
    Ok(out)
}

fn to_rect(r: RECT) -> Rect {
    Rect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }
}

/// The screen rectangles of a text range: one per line it spans.
unsafe fn bounding_rects(range: &IUIAutomationTextRange) -> windows::core::Result<Vec<Rect>> {
    let sa: *mut SAFEARRAY = range.GetBoundingRectangles()?;
    if sa.is_null() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let n = (*sa).rgsabound[0].cElements as usize;
    let data = (*sa).pvData as *const f64;
    if !data.is_null() {
        let values = std::slice::from_raw_parts(data, n);
        for r in values.chunks_exact(4) {
            let rect = Rect { x: r[0].round() as i32, y: r[1].round() as i32, w: r[2].round() as i32, h: r[3].round() as i32 };
            if rect.w > 0 && rect.h > 0 {
                out.push(rect);
            }
        }
    }
    let _ = SafeArrayDestroy(sa);
    Ok(out)
}

/// Types `text` over the current selection, as Unicode key presses. An empty
/// replacement deletes the selection.
fn type_over_selection(text: &str) -> Result<(), String> {
    let key = |vk: VIRTUAL_KEY, scan: u16, flags: u32| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: KEYBD_EVENT_FLAGS(flags), time: 0, dwExtraInfo: 0 } },
    };
    let mut inputs = Vec::new();
    if text.is_empty() {
        inputs.push(key(VK_DELETE, 0, 0));
        inputs.push(key(VK_DELETE, 0, KEYEVENTF_KEYUP.0));
    } else {
        for unit in text.encode_utf16() {
            inputs.push(key(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE.0));
            inputs.push(key(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE.0 | KEYEVENTF_KEYUP.0));
        }
    }
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err("Windows blocked typing into this app (it may be running as administrator). Use Copy instead.".into())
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
