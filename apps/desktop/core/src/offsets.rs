//! Placing model output in the text. Ported from services/api/check.go.

use crate::types::{RawSuggestion, Suggestion};

/// How much text one check may send.
pub const MAX_TEXT_CHARS: usize = 6000;

/// Length in UTF-16 code units.
pub fn utf16_len(s: &str) -> u32 {
    s.chars().map(|c| c.len_utf16() as u32).sum()
}

/// Locates each raw suggestion in `text`. Models list them in order of
/// appearance, so each search starts where the previous match ended, falling
/// back to the start. Suggestions not found, that change nothing, or that
/// overlap one already placed are dropped.
pub fn resolve_offsets(text: &str, raw: &[RawSuggestion]) -> Vec<Suggestion> {
    let mut out: Vec<Suggestion> = Vec::with_capacity(raw.len());
    let mut cursor = 0usize; // byte offset
    for r in raw {
        if r.original.is_empty() || r.original == r.replacement {
            continue;
        }
        let idx = match text[cursor..].find(&r.original) {
            Some(i) => i + cursor,
            None => match text.find(&r.original) {
                Some(i) => i,
                None => continue,
            },
        };
        let end = idx + r.original.len();
        let (s, e) = (utf16_len(&text[..idx]), utf16_len(&text[..end]));
        if overlaps(&out, s, e) {
            continue;
        }
        out.push(Suggestion {
            id: out.len() as u32,
            start: s,
            end: e,
            original: r.original.clone(),
            replacement: r.replacement.clone(),
            kind: r.kind,
            explanation: r.explanation.clone(),
        });
        cursor = end;
    }
    out
}

/// True when [start, end) overlaps a suggestion already placed (UTF-16).
pub fn overlaps(existing: &[Suggestion], start: u32, end: u32) -> bool {
    existing.iter().any(|x| start < x.end && x.start < end)
}

/// Keeps at most MAX_TEXT_CHARS characters, cut at a character boundary.
pub fn truncate(s: &str) -> &str {
    match s.char_indices().nth(MAX_TEXT_CHARS) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

/// Byte offset of a UTF-16 offset in `s` (clamped to the end).
pub fn byte_at_utf16(s: &str, u16_offset: u32) -> usize {
    let mut n = 0u32;
    for (i, c) in s.char_indices() {
        if n >= u16_offset {
            return i;
        }
        n += c.len_utf16() as u32;
    }
    s.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Kind;

    fn raw(o: &str, r: &str) -> RawSuggestion {
        RawSuggestion { original: o.into(), replacement: r.into(), kind: Kind::Grammar, explanation: String::new() }
    }

    #[test]
    fn resolves_offsets() {
        let text = "I has a apple. I has two.";
        let got = resolve_offsets(
            text,
            &[raw("has", "have"), raw("a apple", "an apple"), raw("has", "have"), raw("missing", "x"), raw("two", "two")],
        );
        let spans: Vec<(u32, u32)> = got.iter().map(|s| (s.start, s.end)).collect();
        assert_eq!(spans, vec![(2, 5), (6, 13), (17, 20)]);
    }

    #[test]
    fn resolves_offsets_in_utf16() {
        // The emoji is 2 UTF-16 units; "é" is 1.
        let got = resolve_offsets("😀 café teh", &[raw("teh", "the")]);
        assert_eq!((got[0].start, got[0].end), (8, 11));
    }

    #[test]
    fn truncates_at_a_char_boundary() {
        let long = "é".repeat(MAX_TEXT_CHARS + 5);
        assert_eq!(truncate(&long).chars().count(), MAX_TEXT_CHARS);
        assert_eq!(truncate("short"), "short");
    }

    #[test]
    fn maps_utf16_to_bytes() {
        let s = "😀 café";
        assert_eq!(byte_at_utf16(s, 2), 4);
        assert_eq!(byte_at_utf16(s, 3), 5);
        assert_eq!(byte_at_utf16(s, 99), s.len());
    }
}
