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

/// A rectangle on screen, in physical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(&self, x: i32, y: i32, slack: i32) -> bool {
        x >= self.x - slack && x < self.x + self.w + slack && y >= self.y - slack && y < self.y + self.h + slack
    }

    /// The part of `self` inside `other`, or None when they don't overlap.
    pub fn clip(&self, other: &Rect) -> Option<Rect> {
        let (x0, y0) = (self.x.max(other.x), self.y.max(other.y));
        let (x1, y1) = ((self.x + self.w).min(other.x + other.w), (self.y + self.h).min(other.y + other.h));
        (x1 > x0 && y1 > y0).then_some(Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 })
    }
}

/// A suggestion to place on screen: which words, and where they start in
/// the checked text (UTF-16 units, as the API counts).
#[derive(Clone, Debug)]
pub struct Mark {
    pub id: u32,
    pub start: u32,
    pub original: String,
}

/// Where the field and each mark's words are on screen right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub field: Rect,
    pub marks: Vec<(u32, Vec<Rect>)>,
}

/// Text the user selected in another app's field, and where it is on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Selection {
    pub app: String,
    pub text: String,
    /// One rectangle per line, in physical pixels.
    pub rects: Vec<Rect>,
}

/// Longest selection offered for review, in characters.
pub const MAX_SELECTION_CHARS: usize = 4000;

pub trait TextMonitor {
    /// Reads the focused, editable, non-password text field of another app.
    /// Returns None when there is nothing to check (no field, password field,
    /// read-only content, or our own window).
    fn snapshot(&self) -> Option<FieldSnapshot>;

    /// Finds the marks on screen, if the focused field still holds `text`.
    fn locate(&self, _text: &str, _marks: &[Mark]) -> Option<Layout> {
        None
    }

    /// Replaces the mark's words with `replacement` in the focused field,
    /// only if the field still holds `text` and the words are where expected.
    fn apply(&self, _text: &str, _mark: &Mark, _replacement: &str) -> Result<(), String> {
        Err("Not supported on this system.".into())
    }

    /// The selected text in the focused, editable field of another app.
    fn selection(&self) -> Option<Selection> {
        None
    }

    /// Types `replacement` over the selection, only if the focused field
    /// still has exactly `original` selected.
    fn replace_selection(&self, _original: &str, _replacement: &str) -> Result<(), String> {
        Err("Not supported on this system.".into())
    }

    /// The mouse position, in physical pixels.
    fn cursor(&self) -> Option<(i32, i32)> {
        None
    }

    /// An id for the focused field of another app, if it takes typing, and
    /// the app's process name. Dictation remembers it when the key goes down
    /// and types there later.
    fn focus_id(&self) -> Option<(Vec<i32>, String)> {
        None
    }

    /// Types `text` at the caret, only if the field `focus_id` returned still
    /// has the focus.
    fn type_at_caret(&self, _focus: &[i32], _text: &str) -> Result<(), String> {
        Err("Dictation doesn't work on this system yet.".into())
    }
}

/// How many times `needle` occurs in `text` before the UTF-16 offset
/// `start`: which match of a text search is the mark's.
pub fn occurrence_before(text: &str, needle: &str, start: u32) -> usize {
    if needle.is_empty() {
        return 0;
    }
    text.match_indices(needle).filter(|(i, _)| (text[..*i].encode_utf16().count() as u32) < start).count()
}

#[cfg(test)]
mod tests {
    use super::{occurrence_before, Rect};

    #[test]
    fn counts_earlier_matches() {
        let text = "the cat and the dog and the bird";
        // the third "the" starts at 24
        assert_eq!(occurrence_before(text, "the", 24), 2);
        assert_eq!(occurrence_before(text, "the", 0), 0);
        // UTF-16 offsets: "é" is one unit, two bytes
        assert_eq!(occurrence_before("café the the", "the", 9), 1);
    }

    #[test]
    fn clips_rects() {
        let field = Rect { x: 0, y: 0, w: 100, h: 50 };
        assert_eq!(Rect { x: 90, y: 40, w: 20, h: 20 }.clip(&field), Some(Rect { x: 90, y: 40, w: 10, h: 10 }));
        assert_eq!(Rect { x: 200, y: 0, w: 5, h: 5 }.clip(&field), None);
    }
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
        return macos::AxMonitor::new().map(|m| Box::new(m) as Box<dyn TextMonitor>);
    }
    #[allow(unreachable_code)]
    Err("passive monitoring is not supported on this OS".into())
}
