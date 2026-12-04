//! Passive monitoring of the text field the user is typing in, in any app.
//!
//! Each OS has its own accessibility API, behind the same `TextMonitor` trait:
//! UI Automation on Windows, the Accessibility API (AXUIElement) on macOS.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

/// Text longer than this is not sent whole: only the paragraph at the caret.
pub const MAX_FIELD_CHARS: usize = 6000;

/// What the monitor read from the focused field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldSnapshot {
    /// Executable name of the app that owns the field, e.g. "slack.exe".
    pub app: String,
    pub text: String,
}

pub trait TextMonitor {
    /// Reads the focused, editable, non-password text field of another app.
    /// Returns None when there is nothing to check (no field, password field,
    /// read-only content, or our own window).
    fn snapshot(&self) -> Option<FieldSnapshot>;
}

/// Builds the monitor for the current OS.
pub fn create() -> Result<Box<dyn TextMonitor>, String> {
    #[cfg(windows)]
    {
        return windows::UiaMonitor::new()
            .map(|m| Box::new(m) as Box<dyn TextMonitor>)
            .map_err(|e| format!("UI Automation unavailable: {e}"));
    }
    #[cfg(target_os = "macos")]
    {
        return Ok(Box::new(macos::AxMonitor::new()));
    }
    #[allow(unreachable_code)]
    Err("passive monitoring is not supported on this OS".into())
}
