//! Splits text into sentences, so a small model sees one at a time.

use std::ops::Range;

/// Words that end in a dot without ending the sentence.
const ABBREVIATIONS: [&str; 22] = [
    "mr", "mrs", "ms", "dr", "prof", "sr", "jr", "st", "vs", "etc", "e.g", "i.e", "approx", "dept", "no", "fig", "sra", "srta", "av", "pág", "obs", "ex",
];

/// Byte ranges of the sentences in `text`, without the whitespace between
/// them. A sentence ends at . ! ? or … followed by whitespace, and at a line
/// break.
pub fn sentences(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        let (pos, c) = chars[i];
        let next = chars.get(i + 1).map(|&(_, n)| n);
        let ends = match c {
            '\n' => Some(pos),
            '.' | '!' | '?' | '…' => {
                // Closing quotes and brackets belong to the sentence.
                let mut j = i + 1;
                while let Some(&(_, q)) = chars.get(j) {
                    if matches!(q, '"' | '\'' | '”' | '’' | ')' | ']' | '.' | '!' | '?') {
                        j += 1;
                    } else {
                        break;
                    }
                }
                let after = chars.get(j).map(|&(_, n)| n);
                let at_break = after.map_or(true, char::is_whitespace);
                if at_break && !(c == '.' && is_abbreviation(&text[start..pos])) {
                    i = j - 1;
                    Some(chars.get(j).map_or(text.len(), |&(p, _)| p))
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(end) = ends {
            push_trimmed(text, start..end, &mut out);
            start = end;
        }
        let _ = next;
        i += 1;
    }
    push_trimmed(text, start..text.len(), &mut out);
    out
}

/// The sentence around a UTF-16 offset, for explaining a suggestion.
pub fn sentence_at(text: &str, utf16: u32) -> &str {
    let byte = crate::offsets::byte_at_utf16(text, utf16);
    sentences(text).into_iter().find(|r| r.start <= byte && byte < r.end.max(r.start + 1)).map_or(text, |r| &text[r])
}

fn is_abbreviation(before_dot: &str) -> bool {
    let word = before_dot.rsplit(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("");
    let w = word.to_lowercase();
    // A single letter ("J. Smith") or a known abbreviation.
    (w.chars().count() == 1 && w.chars().all(char::is_alphabetic)) || ABBREVIATIONS.contains(&w.as_str())
}

fn push_trimmed(text: &str, r: Range<usize>, out: &mut Vec<Range<usize>>) {
    let s = &text[r.clone()];
    let lead = s.len() - s.trim_start().len();
    let trail = s.len() - s.trim_end().len();
    if lead + trail < s.len() {
        out.push(r.start + lead..r.end - trail);
    }
}

#[cfg(test)]
mod tests {
    use super::sentences;

    fn split(t: &str) -> Vec<&str> {
        sentences(t).into_iter().map(|r| &t[r]).collect()
    }

    #[test]
    fn splits_on_punctuation_and_lines() {
        assert_eq!(split("Hi there. How are you?  Fine!"), vec!["Hi there.", "How are you?", "Fine!"]);
        assert_eq!(split("first line\nsecond line"), vec!["first line", "second line"]);
        assert_eq!(split("He said \"stop.\" Then left."), vec!["He said \"stop.\"", "Then left."]);
    }

    #[test]
    fn keeps_abbreviations_and_numbers() {
        assert_eq!(split("Talk to Dr. Silva about v2.5 e.g. tomorrow."), vec!["Talk to Dr. Silva about v2.5 e.g. tomorrow."]);
        assert_eq!(split("Fale com a Sra. Ana. Ela sabe."), vec!["Fale com a Sra. Ana.", "Ela sabe."]);
    }

    #[test]
    fn finds_the_sentence_at_an_offset() {
        assert_eq!(super::sentence_at("One. Two here.", 6), "Two here.");
    }

    #[test]
    fn handles_multibyte_text() {
        assert_eq!(split("Não sei… Vou ver amanhã."), vec!["Não sei…", "Vou ver amanhã."]);
        assert!(sentences("   ").is_empty());
    }
}
