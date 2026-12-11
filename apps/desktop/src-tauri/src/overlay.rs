//! Suggestions over the text. A transparent, click-through window laid over
//! the field draws a wavy underline under each suggestion, and resting the
//! mouse on one opens a small popover window above it with the fix.
//! Selecting text shows small "Review" and "Translate" buttons next to it;
//! they grow into a card with a rewrite or a translation that can replace
//! the selection.
//!
//! Runs on the monitor thread, which owns UI Automation. Both windows are
//! created once, never take focus, and are "hidden" by moving them off screen
//! (showing a window on Windows can steal focus from the field).

use crate::checker::Suggestion;
use crate::monitor::{Layout, Mark, Rect, Selection, TextMonitor};
use serde::Serialize;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

pub const OVERLAY: &str = "overlay";
pub const POPOVER: &str = "popover";
pub const SELECTION: &str = "selection";

const OFFSCREEN: i32 = -32000;
/// The popover's size in logical pixels; its page fits the card inside.
const POPOVER_W: f64 = 340.0;
const POPOVER_H: f64 = 230.0;
/// Room around the field for the underlines below its last line.
const PAD: i32 = 8;
const LAYOUT_EVERY: Duration = Duration::from_millis(200);
const OPEN_AFTER: Duration = Duration::from_millis(120);
const CLOSE_AFTER: Duration = Duration::from_millis(400);
/// The selection button and card, in logical pixels.
const CHIP_W: f64 = 230.0;
const CHIP_H: f64 = 44.0;
const CARD_W: f64 = 380.0;
/// The card's height before its page measures it, and the most it may take.
const CARD_H: f64 = 150.0;
const CARD_MAX_H: f64 = 420.0;
const SELECTION_EVERY: Duration = Duration::from_millis(200);
/// A selection must stay put this long before the button shows.
const SELECTION_SETTLE: Duration = Duration::from_millis(500);

pub enum Msg {
    /// A finished check: underline these suggestions while the field holds `text`.
    Show { app: String, text: String, suggestions: Vec<Suggestion> },
    Clear,
    Apply(u32),
    Dismiss(u32),
    /// The selection button was clicked: grow it into the card.
    ExpandSelection,
    CloseSelection,
    /// The card's page measured itself: this tall, in logical pixels.
    FitSelection(f64),
    /// Type this over the selection.
    ReplaceSelection(String),
    /// Dictation: the id of the focused field, if it takes typing, and its app.
    FocusId(Sender<Option<(Vec<i32>, String)>>),
    /// Dictation: type at the caret of that field, if it still has the focus.
    TypeAtCaret { focus: Vec<i32>, text: String, done: Sender<Result<(), String>> },
}

/// Sends to the overlay on the monitor thread. Managed state for the commands.
#[derive(Clone)]
pub struct OverlayTx(pub Sender<Msg>);

impl OverlayTx {
    pub fn send(&self, msg: Msg) {
        let _ = self.0.send(msg);
    }
}

#[tauri::command]
pub fn apply_suggestion(overlay: tauri::State<'_, OverlayTx>, id: u32) {
    overlay.send(Msg::Apply(id));
}

#[tauri::command]
pub fn dismiss_suggestion(overlay: tauri::State<'_, OverlayTx>, id: u32) {
    overlay.send(Msg::Dismiss(id));
}

#[tauri::command]
pub fn expand_selection(overlay: tauri::State<'_, OverlayTx>) {
    overlay.send(Msg::ExpandSelection);
}

#[tauri::command]
pub fn fit_selection(overlay: tauri::State<'_, OverlayTx>, height: f64) {
    overlay.send(Msg::FitSelection(height));
}

#[tauri::command]
pub fn close_selection(overlay: tauri::State<'_, OverlayTx>) {
    overlay.send(Msg::CloseSelection);
}

#[tauri::command]
pub fn replace_selection(overlay: tauri::State<'_, OverlayTx>, text: String) {
    overlay.send(Msg::ReplaceSelection(text));
}

/// Creates the three windows, off screen. Call once at startup.
pub fn create_windows(app: &AppHandle) -> tauri::Result<()> {
    for label in [OVERLAY, POPOVER, SELECTION] {
        let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
            .title("Grammish")
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .resizable(false)
            .focusable(false)
            .focused(false)
            .visible(true)
            .position(OFFSCREEN as f64, OFFSCREEN as f64)
            .inner_size(10.0, 10.0)
            .build()?;
        if label == OVERLAY {
            window.set_ignore_cursor_events(true)?;
        }
    }
    Ok(())
}

#[derive(Clone, Serialize, PartialEq)]
struct MarkView {
    id: u32,
    kind: String,
    /// Relative to the overlay window, in physical pixels.
    rects: Vec<Rect>,
}

#[derive(Clone, Serialize)]
struct PopoverView {
    id: u32,
    kind: String,
    original: String,
    replacement: String,
    explanation: String,
    /// The sentence it sits in, to ask why on demand.
    sentence: String,
}

#[derive(Clone, Serialize)]
struct ApplyResult {
    id: u32,
    error: String,
}

struct Shown {
    app: String,
    text: String,
    items: Vec<Suggestion>,
}

#[derive(Clone, Serialize)]
struct SelectionView {
    app: String,
    text: String,
    /// "chip" (the button) or "card" (the rewrite).
    mode: &'static str,
}

#[derive(Clone, Serialize)]
struct SelectionResult {
    error: String,
}

/// The selection being offered, and the window around it.
struct Selected {
    sel: Selection,
    seen_at: Instant,
    /// Where its window is, once shown.
    rect: Option<Rect>,
    expanded: bool,
    /// The card's height as its page measured it, in logical pixels.
    card_h: f64,
}

struct Open {
    id: u32,
    rect: Rect,
    away_since: Option<Instant>,
}

pub struct Overlay {
    app: AppHandle,
    rx: Receiver<Msg>,
    shown: Option<Shown>,
    layout: Option<Layout>,
    laid_out_at: Instant,
    overlay_rect: Option<Rect>,
    popover: Option<Open>,
    /// The mark under the mouse, and since when: the popover opens after a short rest.
    hovering: Option<(u32, Instant)>,
    selected: Option<Selected>,
    /// The last selection closed by the person: not offered again.
    declined: Option<String>,
    selection_polled_at: Instant,
}

impl Overlay {
    pub fn new(app: AppHandle, rx: Receiver<Msg>) -> Self {
        Self {
            app, rx, shown: None, layout: None, laid_out_at: Instant::now(), overlay_rect: None, popover: None, hovering: None,
            selected: None, declined: None, selection_polled_at: Instant::now(),
        }
    }

    /// One step: take messages, follow the field on screen, and open or close
    /// the popover under the mouse. Call about every 80 ms.
    pub fn tick(&mut self, mon: &dyn TextMonitor, enabled: bool) {
        while let Ok(msg) = self.rx.try_recv() {
            self.handle(msg, mon);
        }
        if !enabled {
            self.set_layout(None);
            self.close_selection();
            return;
        }
        self.follow_selection(mon);
        if self.shown.is_none() {
            self.set_layout(None);
            return;
        }
        if self.laid_out_at.elapsed() >= LAYOUT_EVERY {
            self.laid_out_at = Instant::now();
            let layout = self.shown.as_ref().and_then(|s| mon.locate(&s.text, &marks(&s.items))).filter(|l| !l.marks.is_empty());
            self.set_layout(layout);
        }
        self.follow_mouse(mon);
    }

    fn handle(&mut self, msg: Msg, mon: &dyn TextMonitor) {
        match msg {
            Msg::Show { app, text, suggestions } => {
                self.shown = (!suggestions.is_empty()).then_some(Shown { app, text, items: suggestions });
                self.relayout_now();
            }
            Msg::Clear => {
                self.shown = None;
                self.set_layout(None);
            }
            Msg::Dismiss(id) => {
                self.forget(id);
                self.relayout_now();
            }
            Msg::Apply(id) => {
                let Some(shown) = &self.shown else { return };
                let Some(s) = shown.items.iter().find(|s| s.id == id) else { return };
                let mark = Mark { id, start: s.start, original: s.original.clone() };
                let result = mon.apply(&shown.text, &mark, &s.replacement);
                let error = result.err().unwrap_or_default();
                // Every fix typed into another app is recorded, without the text.
                self.audit(&shown.app, &s.original, &s.replacement, if error.is_empty() { format!("applied {}", s.kind.as_str()) } else { format!("refused: {error}") });
                let _ = self.app.emit_to(POPOVER, "popover:result", ApplyResult { id, error: error.clone() });
                if error.is_empty() {
                    // The text changed under every other mark too: wait for the next check.
                    self.shown = None;
                    self.set_layout(None);
                }
            }
            Msg::ExpandSelection => {
                let Some(selected) = &mut self.selected else { return };
                selected.expanded = true;
                self.place_selection();
            }
            Msg::FitSelection(height) => {
                let Some(selected) = &mut self.selected else { return };
                selected.card_h = height.clamp(60.0, CARD_MAX_H);
                self.place_selection();
            }
            Msg::CloseSelection => {
                self.declined = self.selected.as_ref().map(|s| s.sel.text.clone());
                self.close_selection();
            }
            Msg::FocusId(reply) => {
                let _ = reply.send(mon.focus_id());
            }
            Msg::TypeAtCaret { focus, text, done } => {
                let result = mon.type_at_caret(&focus, &text);
                self.audit("dictation", "", &text, match &result { Ok(()) => "applied dictation".into(), Err(e) => format!("refused: {e}") });
                let _ = done.send(result);
            }
            Msg::ReplaceSelection(replacement) => {
                let Some(selected) = &self.selected else { return };
                let result = mon.replace_selection(&selected.sel.text, &replacement);
                let error = result.err().unwrap_or_default();
                self.audit(&selected.sel.app, &selected.sel.text, &replacement, if error.is_empty() { "applied rewrite".into() } else { format!("refused: {error}") });
                let _ = self.app.emit_to(SELECTION, "selection:result", SelectionResult { error: error.clone() });
                if error.is_empty() {
                    self.close_selection();
                }
            }
        }
    }

    /// Records a change typed into another app, with hashes and no text.
    fn audit(&self, app: &str, original: &str, replacement: &str, outcome: String) {
        if let Some(ai) = self.app.try_state::<std::sync::Arc<crate::ai::Ai>>() {
            if let Some(store) = ai.store.as_ref() {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
                store.audit(now, app, original, replacement, &outcome);
            }
        }
    }

    fn is_off_in(&self, app: &str) -> bool {
        self.app.try_state::<std::sync::Arc<crate::ai::Ai>>().is_some_and(|ai| ai.is_off_in(app))
    }

    /// Offers a review of the selected text: the button once the selection
    /// settles, the card after a click. The card stays while the mouse is on it.
    fn follow_selection(&mut self, mon: &dyn TextMonitor) {
        if self.selection_polled_at.elapsed() < SELECTION_EVERY {
            return;
        }
        self.selection_polled_at = Instant::now();
        let current = mon.selection();
        let mouse_on_card = match (&self.selected, mon.cursor()) {
            (Some(Selected { rect: Some(r), expanded: true, .. }), Some((x, y))) => r.contains(x, y, 0),
            _ => false,
        };
        let same = matches!((&self.selected, &current), (Some(s), Some(c)) if s.sel.text == c.text);
        if same {
            let Some(selected) = &mut self.selected else { return };
            let moved = current.as_ref().is_some_and(|c| c.rects != selected.sel.rects);
            if let Some(c) = current {
                selected.sel = c;
            }
            let ready = selected.rect.is_none() && selected.seen_at.elapsed() >= SELECTION_SETTLE;
            if (ready && self.popover.is_none()) || (moved && selected.rect.is_some()) {
                self.place_selection();
            }
            return;
        }
        if mouse_on_card {
            return;
        }
        self.close_selection();
        if let Some(sel) = current {
            if self.declined.as_deref() == Some(sel.text.as_str()) || self.is_off_in(&sel.app) {
                return;
            }
            self.declined = None;
            self.selected = Some(Selected { sel, seen_at: Instant::now(), rect: None, expanded: false, card_h: CARD_H });
        }
    }

    /// Puts the button (or the card) by the selection: below its last line,
    /// or above its first when there is no room; kept on the screen. The card
    /// is as tall as its page asks, and grows away from the selection.
    fn place_selection(&mut self) {
        let Some(window) = self.app.get_webview_window(SELECTION) else { return };
        let Some(selected) = &mut self.selected else { return };
        let (Some(first), Some(last)) = (selected.sel.rects.first().copied(), selected.sel.rects.last().copied()) else { return };
        let monitor = window.monitor_from_point(last.x as f64, last.y as f64).ok().flatten();
        let scale = monitor.as_ref().map(|m| m.scale_factor()).unwrap_or(1.0);
        let (lw, lh) = if selected.expanded { (CARD_W, selected.card_h) } else { (CHIP_W, CHIP_H) };
        let (w, h) = ((lw * scale) as i32, (lh * scale) as i32);
        let (mx, my, mw, mh) = monitor
            .as_ref()
            .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32))
            .unwrap_or((0, 0, i32::MAX / 2, i32::MAX / 2));
        let gap = (4.0 * scale) as i32;
        let mut y = last.y + last.h + gap;
        if y + h > my + mh {
            y = first.y - h - gap;
        }
        let x = if selected.expanded { first.x - (12.0 * scale) as i32 } else { last.x + last.w - w / 2 };
        let x = x.clamp(mx, (mx + mw - w).max(mx));
        let y = y.clamp(my, (my + mh - h).max(my));
        let rect = Rect { x, y, w, h };
        let view = SelectionView { app: selected.sel.app.clone(), text: selected.sel.text.clone(), mode: if selected.expanded { "card" } else { "chip" } };
        let changed = selected.rect != Some(rect);
        selected.rect = Some(rect);
        let _ = self.app.emit_to(SELECTION, "selection:show", view);
        if changed {
            self.move_window(SELECTION, Some(rect));
        }
    }

    fn close_selection(&mut self) {
        if let Some(selected) = self.selected.take() {
            if selected.rect.is_some() {
                self.move_window(SELECTION, None);
                let _ = self.app.emit_to(SELECTION, "selection:hide", ());
            }
        }
    }

    fn forget(&mut self, id: u32) {
        if let Some(shown) = &mut self.shown {
            shown.items.retain(|s| s.id != id);
            if shown.items.is_empty() {
                self.shown = None;
            }
        }
        self.close_popover();
    }

    fn relayout_now(&mut self) {
        self.close_popover();
        self.laid_out_at = Instant::now() - LAYOUT_EVERY;
    }

    fn set_layout(&mut self, layout: Option<Layout>) {
        if layout == self.layout {
            return;
        }
        self.layout = layout;
        let Some(layout) = &self.layout else {
            self.move_window(OVERLAY, None);
            self.overlay_rect = None;
            let _ = self.app.emit_to(OVERLAY, "overlay:marks", Vec::<MarkView>::new());
            self.close_popover();
            return;
        };
        let area = Rect { x: layout.field.x - PAD, y: layout.field.y - PAD, w: layout.field.w + 2 * PAD, h: layout.field.h + 2 * PAD };
        if self.overlay_rect != Some(area) {
            self.move_window(OVERLAY, Some(area));
            self.overlay_rect = Some(area);
        }
        let kinds = self.shown.as_ref().map(|s| &s.items);
        let views: Vec<MarkView> = layout
            .marks
            .iter()
            .map(|(id, rects)| MarkView {
                id: *id,
                kind: kinds.and_then(|k| k.iter().find(|s| s.id == *id)).map(|s| s.kind.as_str().to_string()).unwrap_or_default(),
                rects: rects.iter().map(|r| Rect { x: r.x - area.x, y: r.y - area.y, w: r.w, h: r.h }).collect(),
            })
            .collect();
        let _ = self.app.emit_to(OVERLAY, "overlay:marks", views);
    }

    fn follow_mouse(&mut self, mon: &dyn TextMonitor) {
        let (Some(layout), Some((x, y))) = (&self.layout, mon.cursor()) else { return };
        let hit = layout.marks.iter().find(|(_, rects)| rects.iter().any(|r| r.contains(x, y, 3))).map(|(id, _)| *id);
        let now = Instant::now();

        match hit {
            Some(id) => {
                if let Some(open) = &mut self.popover {
                    if open.id == id {
                        open.away_since = None;
                        return;
                    }
                }
                let since = match self.hovering {
                    Some((h, t)) if h == id => t,
                    _ => {
                        self.hovering = Some((id, now));
                        now
                    }
                };
                if now - since >= OPEN_AFTER {
                    self.open_popover(id);
                }
            }
            None => {
                self.hovering = None;
                let Some(open) = &mut self.popover else { return };
                if open.rect.contains(x, y, 0) {
                    open.away_since = None;
                } else if now - *open.away_since.get_or_insert(now) >= CLOSE_AFTER {
                    self.close_popover();
                }
            }
        }
    }

    fn open_popover(&mut self, id: u32) {
        let Some(layout) = &self.layout else { return };
        let Some((_, rects)) = layout.marks.iter().find(|(m, _)| *m == id) else { return };
        let Some(shown) = self.shown.as_ref() else { return };
        let Some(s) = shown.items.iter().find(|s| s.id == id) else { return };
        let sentence = grammish_core::ai::segment::sentence_at(&shown.text, s.start).to_string();
        let Some(window) = self.app.get_webview_window(POPOVER) else { return };
        let anchor = rects[0];

        // Above the words, or below when there is no room; kept on the screen.
        let monitor = window.monitor_from_point(anchor.x as f64, anchor.y as f64).ok().flatten();
        let scale = monitor.as_ref().map(|m| m.scale_factor()).unwrap_or(1.0);
        let (w, h) = ((POPOVER_W * scale) as i32, (POPOVER_H * scale) as i32);
        let (mx, my, mw, mh) = monitor
            .as_ref()
            .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32))
            .unwrap_or((0, 0, i32::MAX / 2, i32::MAX / 2));
        let gap = (6.0 * scale) as i32;
        let mut y = anchor.y - h - gap;
        if y < my {
            y = anchor.y + anchor.h + gap;
        }
        let x = (anchor.x - (12.0 * scale) as i32).clamp(mx, (mx + mw - w).max(mx));
        let y = y.clamp(my, (my + mh - h).max(my));
        let rect = Rect { x, y, w, h };

        let _ = self.app.emit_to(
            POPOVER,
            "popover:show",
            PopoverView { id, kind: s.kind.as_str().to_string(), original: s.original.clone(), replacement: s.replacement.clone(), explanation: s.explanation.clone(), sentence },
        );
        self.move_window(POPOVER, Some(rect));
        self.popover = Some(Open { id, rect, away_since: None });
        self.hovering = None;
    }

    fn close_popover(&mut self) {
        if self.popover.take().is_some() {
            self.move_window(POPOVER, None);
        }
        self.hovering = None;
    }

    /// Puts a window at `rect` (physical pixels), or off screen.
    fn move_window(&self, label: &str, rect: Option<Rect>) {
        let Some(window) = self.app.get_webview_window(label) else { return };
        match rect {
            Some(r) => {
                let _ = window.set_size(PhysicalSize::new(r.w.max(1) as u32, r.h.max(1) as u32));
                let _ = window.set_position(PhysicalPosition::new(r.x, r.y));
            }
            None => {
                let _ = window.set_position(PhysicalPosition::new(OFFSCREEN, OFFSCREEN));
            }
        }
    }
}

fn marks(items: &[Suggestion]) -> Vec<Mark> {
    items.iter().map(|s| Mark { id: s.id, start: s.start, original: s.original.clone() }).collect()
}
