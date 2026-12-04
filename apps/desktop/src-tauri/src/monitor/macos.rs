//! macOS implementation over the Accessibility API. Not implemented yet:
//! planned after the Windows monitor is validated. It will read
//! kAXFocusedUIElementAttribute from the system-wide AXUIElement, then
//! kAXValueAttribute / kAXSelectedTextRangeAttribute, and needs the user to
//! grant Accessibility permission (AXIsProcessTrustedWithOptions).

use super::{FieldSnapshot, TextMonitor};

pub struct AxMonitor;

impl AxMonitor {
    pub fn new() -> Self {
        eprintln!("grammish: macOS monitor not implemented yet");
        Self
    }
}

impl TextMonitor for AxMonitor {
    fn snapshot(&self) -> Option<FieldSnapshot> {
        None
    }
}
