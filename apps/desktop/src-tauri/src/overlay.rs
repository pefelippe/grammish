//! Suggestions over the text. A transparent, click-through window laid over
//! the field draws a wavy underline under each suggestion, and resting the
//! mouse on one opens a small popover window above it with the fix.
//!
//! Runs on the monitor thread, which owns UI Automation. Both windows are
//! created once, never take focus, and are "hidden" by moving them off screen
//! (showing a window on Windows can steal focus from the field).

use crate::checker::Suggestion;
use crate::monitor::{Layout, Mark, Rect, TextMonitor};
use serde::Serialize;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

pub const OVERLAY: &str = "overlay";
pub const POPOVER: &str = "popover";

const OFFSCREEN: i32 = -32000;
/// The popover's size in logical pixels; its page fits the card inside.
const POPOVER_W: f64 = 340.0;
const POPOVER_H: f64 = 200.0;
/// Room around the field for the underlines below its last line.
const PAD: i32 = 8;
const LAYOUT_EVERY: Duration = Duration::from_millis(200);
const OPEN_AFTER: Duration = Duration::from_millis(120);
const CLOSE_AFTER: Duration = Duration::from_millis(400);

pub enum Msg {
    /// A finished check: underline these suggestions while the field holds `text`.
    Show { app: String, text: String, suggestions: Vec<Suggestion> },
    Clear,
    Apply(u32),
    Dismiss(u32),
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

/// Creates the two windows, off screen. Call once at startup.
pub fn create_windows(app: &AppHandle) -> tauri::Result<()> {
    for label in [OVERLAY, POPOVER] {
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
}

impl Overlay {
    pub fn new(app: AppHandle, rx: Receiver<Msg>) -> Self {
        Self { app, rx, shown: None, layout: None, laid_out_at: Instant::now(), overlay_rect: None, popover: None, hovering: None }
    }

    /// One step: take messages, follow the field on screen, and open or close
    /// the popover under the mouse. Call about every 80 ms.
    pub fn tick(&mut self, mon: &dyn TextMonitor, enabled: bool) {
        while let Ok(msg) = self.rx.try_recv() {
            self.handle(msg, mon);
        }
        if !enabled || self.shown.is_none() {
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
                if let Some(ai) = self.app.try_state::<std::sync::Arc<crate::ai::Ai>>() {
                    if let Some(store) = ai.store.as_ref() {
                        let outcome = if error.is_empty() { format!("applied {}", s.kind.as_str()) } else { format!("refused: {error}") };
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
                        store.audit(now, &shown.app, &s.original, &s.replacement, &outcome);
                    }
                }
                let _ = self.app.emit_to(POPOVER, "popover:result", ApplyResult { id, error: error.clone() });
                if error.is_empty() {
                    // The text changed under every other mark too: wait for the next check.
                    self.shown = None;
                    self.set_layout(None);
                }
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
