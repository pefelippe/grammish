//! macOS monitor over the Accessibility API (AXUIElement): the focused
//! element of the frontmost app, its role and its value. Needs the
//! Accessibility permission (System Settings > Privacy & Security >
//! Accessibility); without it, nothing is read and the panel says why.
//!
//! Underlines over the text and applying a fix in the field are not done
//! on macOS yet: suggestions show in the panel.

use super::{FieldSnapshot, TextMonitor, MAX_FIELD_CHARS};
use std::ffi::c_void;
use std::os::raw::{c_char, c_int, c_long};

type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type AXUIElementRef = *const c_void;
type AXError = i32;
type CFIndex = c_long;
type CFTypeID = usize;

const K_AX_ERROR_SUCCESS: AXError = 0;
const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateSystemWide() -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(element: AXUIElementRef, attribute: CFStringRef, value: *mut CFTypeRef) -> AXError;
    fn AXUIElementGetPid(element: AXUIElementRef, pid: *mut c_int) -> AXError;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: CFTypeRef);
    fn CFGetTypeID(cf: CFTypeRef) -> CFTypeID;
    fn CFStringGetTypeID() -> CFTypeID;
    fn CFStringCreateWithBytes(alloc: CFTypeRef, bytes: *const u8, len: CFIndex, encoding: u32, external: bool) -> CFStringRef;
    fn CFStringGetLength(s: CFStringRef) -> CFIndex;
    fn CFStringGetMaximumSizeForEncoding(len: CFIndex, encoding: u32) -> CFIndex;
    fn CFStringGetCString(s: CFStringRef, buffer: *mut c_char, size: CFIndex, encoding: u32) -> bool;
}

extern "C" {
    fn proc_name(pid: c_int, buffer: *mut c_void, size: u32) -> c_int;
}

/// A CoreFoundation object we own, released on drop.
struct Owned(CFTypeRef);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

fn cf_string(s: &str) -> Owned {
    Owned(unsafe { CFStringCreateWithBytes(std::ptr::null(), s.as_ptr(), s.len() as CFIndex, K_CF_STRING_ENCODING_UTF8, false) })
}

fn to_string(s: CFTypeRef) -> Option<String> {
    unsafe {
        if s.is_null() || CFGetTypeID(s) != CFStringGetTypeID() {
            return None;
        }
        let size = CFStringGetMaximumSizeForEncoding(CFStringGetLength(s), K_CF_STRING_ENCODING_UTF8) + 1;
        let mut buf = vec![0u8; size as usize];
        if !CFStringGetCString(s, buf.as_mut_ptr() as *mut c_char, size, K_CF_STRING_ENCODING_UTF8) {
            return None;
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        Some(String::from_utf8_lossy(&buf[..end]).into_owned())
    }
}

fn attribute(el: AXUIElementRef, name: &str) -> Option<Owned> {
    let key = cf_string(name);
    let mut out: CFTypeRef = std::ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(el, key.0, &mut out) };
    (err == K_AX_ERROR_SUCCESS && !out.is_null()).then_some(Owned(out))
}

fn string_attribute(el: AXUIElementRef, name: &str) -> Option<String> {
    attribute(el, name).and_then(|v| to_string(v.0))
}

fn process(pid: c_int) -> String {
    let mut buf = [0u8; 256];
    let n = unsafe { proc_name(pid, buf.as_mut_ptr() as *mut c_void, buf.len() as u32) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf8_lossy(&buf[..n as usize]).into_owned()
}

pub struct AxMonitor {
    system: Owned,
    own_pid: c_int,
}

// The system-wide element is only used from the monitor thread.
unsafe impl Send for AxMonitor {}

impl AxMonitor {
    pub fn new() -> Result<Self, String> {
        if !unsafe { AXIsProcessTrusted() } {
            // Opens the right pane; the person turns Grammish on and restarts it.
            let _ = std::process::Command::new("open").arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility").spawn();
            return Err("Grammish needs the Accessibility permission to read what you type. Turn it on in System Settings > Privacy & Security > Accessibility, then open Grammish again.".into());
        }
        Ok(Self { system: Owned(unsafe { AXUIElementCreateSystemWide() }), own_pid: std::process::id() as c_int })
    }
}

impl TextMonitor for AxMonitor {
    fn snapshot(&self) -> Option<FieldSnapshot> {
        let focused = attribute(self.system.0, "AXFocusedUIElement")?;
        let mut pid: c_int = 0;
        if unsafe { AXUIElementGetPid(focused.0, &mut pid) } != K_AX_ERROR_SUCCESS || pid == self.own_pid {
            return None;
        }
        let role = string_attribute(focused.0, "AXRole").unwrap_or_default();
        let subrole = string_attribute(focused.0, "AXSubrole").unwrap_or_default();
        // Password fields are never read.
        if role == "AXSecureTextField" || subrole == "AXSecureTextField" {
            return None;
        }
        if !matches!(role.as_str(), "AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField") {
            return None;
        }
        let text = string_attribute(focused.0, "AXValue")?;
        if text.chars().count() > MAX_FIELD_CHARS {
            return None;
        }
        Some(FieldSnapshot { app: process(pid), text })
    }
}
