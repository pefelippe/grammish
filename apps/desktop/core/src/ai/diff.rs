//! Format B: the model returns the corrected sentence and the suggestions
//! come from a word diff, here, so a small model never has to count offsets.

use crate::types::Kind;
use std::ops::Range;

/// One change in a sentence. `range` is in bytes of the original sentence.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub range: Range<usize>,
    pub original: String,
    pub replacement: String,
    pub kind: Kind,
}

/// Words (letters, digits, apostrophes), runs of whitespace, and single
/// punctuation marks, with their byte ranges.
fn tokens(s: &str) -> Vec<(Range<usize>, &str)> {
    let mut out = Vec::new();
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        let class = class(c);
        let mut end = i + c.len_utf8();
        if class != 2 {
            while let Some(&(j, n)) = it.peek() {
                if self::class(n) == class {
                    end = j + n.len_utf8();
                    it.next();
                } else {
                    break;
                }
            }
        }
        out.push((i..end, &s[i..end]));
    }
    out
}

fn class(c: char) -> u8 {
    if c.is_alphanumeric() || c == '\'' || c == '’' || c == '-' {
        0
    } else if c.is_whitespace() {
        1
    } else {
        2
    }
}

/// The edits that turn `original` into `corrected`.
pub fn diff(original: &str, corrected: &str) -> Vec<Edit> {
    let a = tokens(original);
    let b = tokens(corrected);
    let (n, m) = (a.len(), b.len());
    // Longest common subsequence over tokens; sentences are short.
    let mut lcs = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i].1 == b[j].1 { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
        }
    }
    // Hunks of (a range, b range) in token indexes.
    let mut hunks: Vec<(Range<usize>, Range<usize>)> = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && a[i].1 == b[j].1 {
            i += 1;
            j += 1;
            continue;
        }
        let (si, sj) = (i, j);
        while (i < n || j < m) && !(i < n && j < m && a[i].1 == b[j].1) {
            if j >= m || (i < n && lcs[i + 1][j] >= lcs[i][j + 1]) {
                i += 1;
            } else {
                j += 1;
            }
        }
        hunks.push((si..i, sj..j));
    }
    // Join hunks split by a single space: "has went" → "went" is one edit.
    let mut merged: Vec<(Range<usize>, Range<usize>)> = Vec::new();
    for h in hunks {
        if let Some(last) = merged.last_mut() {
            let gap_a = last.0.end..h.0.start;
            let gap_b = last.1.end..h.1.start;
            if gap_a.len() <= 1 && gap_b.len() <= 1 && a[gap_a.clone()].iter().all(|t| t.1.trim().is_empty()) {
                last.0.end = h.0.end;
                last.1.end = h.1.end;
                continue;
            }
        }
        merged.push(h);
    }
    let text = |toks: &[(Range<usize>, &str)], r: &Range<usize>, src: &str| -> (Range<usize>, String) {
        if r.is_empty() {
            return (0..0, String::new());
        }
        let span = toks[r.start].0.start..toks[r.end - 1].0.end;
        (span.clone(), src[span].to_string())
    };
    let mut out = Vec::new();
    for (mut ra, mut rb) in merged {
        // Whitespace-only changes aren't worth a suggestion.
        let (_, oa) = text(&a, &ra, original);
        let (_, ob) = text(&b, &rb, corrected);
        if oa.trim().is_empty() && ob.trim().is_empty() {
            continue;
        }
        // An insertion has nothing to underline and a deletion would suggest
        // an empty fix: take the next word along ("to meeting" → "to the
        // meeting", "has went" → "went"), or the previous one at the end.
        if oa.trim().is_empty() || ob.trim().is_empty() {
            if ra.end < n && rb.end < m && a[ra.end].1 == b[rb.end].1 {
                ra.end += 1;
                rb.end += 1;
            } else if ra.start > 0 && rb.start > 0 && a[ra.start - 1].1 == b[rb.start - 1].1 {
                ra.start -= 1;
                rb.start -= 1;
            } else {
                continue;
            }
        }
        // Trim whitespace at the edges of the underline.
        while ra.len() > 1 && a[ra.start].1.trim().is_empty() && rb.start < rb.end && b[rb.start].1 == a[ra.start].1 {
            ra.start += 1;
            rb.start += 1;
        }
        let (span, orig) = text(&a, &ra, original);
        let (_, repl) = text(&b, &rb, corrected);
        let repl = repl.trim().to_string();
        if orig.trim() == repl {
            continue;
        }
        let kind = kind_of(orig.trim(), &repl);
        out.push(Edit { range: span, original: orig, replacement: repl, kind });
    }
    out
}

/// A misspelling when one word becomes a similar word; grammar otherwise.
fn kind_of(original: &str, replacement: &str) -> Kind {
    let one_word = |s: &str| !s.is_empty() && s.chars().all(|c| class(c) == 0);
    if !(one_word(original) && one_word(replacement)) {
        return Kind::Grammar;
    }
    let (a, b) = (original.to_lowercase(), replacement.to_lowercase());
    let strip = |s: &str| s.replace(['\'', '’'], "");
    if strip(&a) == strip(&b) && a != b {
        return Kind::Grammar; // its → it's
    }
    if a == b {
        return Kind::Spelling; // capitalization
    }
    let d = levenshtein(&a, &b);
    let longest = a.chars().count().max(b.chars().count());
    if d <= 2 || d * 3 <= longest {
        Kind::Spelling
    } else {
        Kind::Grammar
    }
}

pub(crate) fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + (ca != *cb) as usize).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Share of the original's words the correction changed, 0.0 to 1.0. A
/// small model that rewrites the whole sentence fails the guard.
pub fn changed_share(original: &str, edits: &[Edit]) -> f32 {
    let words = original.split_whitespace().count().max(1);
    let changed: usize = edits.iter().map(|e| e.original.split_whitespace().count().max(1)).sum();
    changed as f32 / words as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(a: &str, b: &str) -> Vec<(String, String, Kind)> {
        diff(a, b).into_iter().map(|e| (e.original, e.replacement, e.kind)).collect()
    }

    #[test]
    fn finds_word_edits() {
        let e = pairs("I has went to the meeting and we discused the budjet.", "I went to the meeting and we discussed the budget.");
        assert_eq!(
            e,
            vec![
                ("has went".into(), "went".into(), Kind::Grammar),
                ("discused".into(), "discussed".into(), Kind::Spelling),
                ("budjet".into(), "budget".into(), Kind::Spelling)
            ]
        );
    }

    #[test]
    fn insertions_take_a_neighbour() {
        assert_eq!(pairs("I went to meeting.", "I went to the meeting."), vec![("meeting".into(), "the meeting".into(), Kind::Grammar)]);
        assert_eq!(pairs("Their late", "They're late"), vec![("Their".into(), "They're".into(), Kind::Grammar)]);
        assert_eq!(pairs("its done", "it's done"), vec![("its".into(), "it's".into(), Kind::Grammar)]);
    }

    #[test]
    fn ranges_point_into_the_original() {
        let s = "Eu vou na reunião amanhã.";
        let e = diff(s, "Eu vou à reunião amanhã.");
        assert_eq!(e.len(), 1);
        assert_eq!(&s[e[0].range.clone()], "na");
        assert_eq!(e[0].replacement, "à");
    }

    #[test]
    fn no_edits_for_the_same_text() {
        assert!(diff("All good here.", "All good here.").is_empty());
        assert!(diff("two  spaces", "two spaces").is_empty());
    }

    #[test]
    fn rewrites_change_most_words() {
        let s = "this is fine";
        assert!(changed_share(s, &diff(s, "Everything looks great to me")) > 0.5);
    }
}
