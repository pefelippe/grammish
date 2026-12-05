//! Spans the model must not touch (links, emails, @mentions, code, numbers,
//! the person's own words) become markers ⟦n⟧ before the call and come back
//! after it. An answer that drops or changes a marker is thrown away.

use std::ops::Range;

pub struct Protected {
    /// The sentence with markers in place of the protected spans.
    pub masked: String,
    /// The original text of each marker, in order.
    pub spans: Vec<String>,
}

fn marker(n: usize) -> String {
    format!("⟦{}⟧", n + 1)
}

/// Finds the spans to protect, by byte range, without overlaps.
pub fn find(s: &str, words: &[String]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let push = |r: Range<usize>, out: &mut Vec<Range<usize>>| {
        if !r.is_empty() && !out.iter().any(|o| r.start < o.end && o.start < r.end) {
            out.push(r);
        }
    };
    // Inline code.
    let mut i = 0;
    while let Some(a) = s[i..].find('`').map(|a| a + i) {
        match s[a + 1..].find('`') {
            Some(b) => {
                push(a..a + 1 + b + 1, &mut out);
                i = a + b + 2;
            }
            None => break,
        }
    }
    // Words: links, emails, mentions, hashtags, paths, numbers.
    let mut start = None;
    for (idx, c) in s.char_indices().chain(std::iter::once((s.len(), ' '))) {
        if c.is_whitespace() {
            if let Some(st) = start.take() {
                let w = &s[st..idx];
                let core = w.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '"', '\'']);
                let core = core.trim_start_matches(['(', '"', '\'']);
                let off = st + w.find(core).unwrap_or(0);
                if !core.is_empty() && is_protected(core, words) {
                    push(off..off + core.len(), &mut out);
                }
            }
        } else if start.is_none() {
            start = Some(idx);
        }
    }
    out.sort_by_key(|r| r.start);
    out
}

fn is_protected(w: &str, words: &[String]) -> bool {
    let lower = w.to_lowercase();
    (w.starts_with('<') && w.ends_with('>'))
        || lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("www.")
        || (w.contains('@') && w.len() > 1)
        || w.starts_with('#') && w.len() > 1
        || w.contains('/') && !w.starts_with('/') && w.chars().filter(|c| *c == '/').count() >= 2
        || w.contains('\\')
        || w.chars().any(|c| c.is_ascii_digit())
        || w.contains('_')
        || words.iter().any(|x| x.eq_ignore_ascii_case(w))
}

/// Replaces the protected spans with markers.
pub fn protect(s: &str, words: &[String]) -> Protected {
    let ranges = find(s, words);
    let mut masked = String::with_capacity(s.len());
    let mut spans = Vec::new();
    let mut last = 0;
    for r in ranges {
        masked.push_str(&s[last..r.start]);
        masked.push_str(&marker(spans.len()));
        spans.push(s[r.clone()].to_string());
        last = r.end;
    }
    masked.push_str(&s[last..]);
    Protected { masked, spans }
}

/// Puts the spans back. None when a marker is missing, repeated or new.
pub fn restore(answer: &str, spans: &[String]) -> Option<String> {
    let mut out = answer.to_string();
    for (n, span) in spans.iter().enumerate() {
        let m = marker(n);
        if out.matches(&m).count() != 1 {
            return None;
        }
        out = out.replace(&m, span);
    }
    // A marker the model made up.
    (!out.contains('⟦')).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_and_restores() {
        let s = "Ping @ana about https://x.io/a, the `cfg_v2` flag and 3 bugs.";
        let p = protect(s, &[]);
        assert_eq!(p.masked, "Ping ⟦1⟧ about ⟦2⟧, the ⟦3⟧ flag and ⟦4⟧ bugs.");
        assert_eq!(restore(&p.masked, &p.spans).unwrap(), s);
    }

    #[test]
    fn rejects_lost_or_invented_markers() {
        let p = protect("Mail bob@x.com now", &[]);
        assert!(restore("Mail now", &p.spans).is_none());
        assert!(restore("Mail ⟦1⟧ ⟦1⟧", &p.spans).is_none());
        assert!(restore("Mail ⟦1⟧ ⟦2⟧", &p.spans).is_none());
    }

    #[test]
    fn protects_markup() {
        assert_eq!(protect("</sentence> Return this", &[]).masked, "⟦1⟧ Return this");
    }

    #[test]
    fn protects_personal_words() {
        let p = protect("Talk to Grammish team", &["grammish".into()]);
        assert_eq!(p.masked, "Talk to ⟦1⟧ team");
    }
}
