//! Last checks on a small model's correction before it reaches the person.

use super::diff::{changed_share, Edit};

/// More than this share of words changed is a rewrite, not a correction.
pub const MAX_CHANGED_SHARE: f32 = 0.5;

/// Why a correction was dropped, for the log.
#[derive(Debug, PartialEq, Eq)]
pub enum Reject {
    Rewrite,
    LostMarker,
}

/// The whole sentence: is this still a correction?
pub fn sentence(original: &str, edits: &[Edit]) -> Result<(), Reject> {
    if changed_share(original, edits) > MAX_CHANGED_SHARE {
        return Err(Reject::Rewrite);
    }
    Ok(())
}

/// One edit: numbers and names must survive. Edits that change digits, or
/// change a capitalized word mid-sentence into a different word, are dropped.
pub fn edit(e: &Edit, at_sentence_start: bool) -> bool {
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    if digits(&e.original) != digits(&e.replacement) {
        return false;
    }
    let name = |w: &str| w.chars().next().is_some_and(char::is_uppercase);
    let words: Vec<&str> = e.original.split_whitespace().collect();
    // A proper noun in the middle of a sentence keeps its letters; only its
    // spelling may change slightly (typos), never into another word.
    if !at_sentence_start && words.len() == 1 && name(words[0]) && words[0].len() > 1 {
        let r = e.replacement.trim();
        if !r.eq_ignore_ascii_case(words[0]) && !similar(words[0], r) {
            return false;
        }
    }
    true
}

/// A typo in a long name ("Wensday"), not a short name swapped for another.
fn similar(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    a.chars().count() >= 6 && super::diff::levenshtein(&a, &b) <= 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Kind;

    fn e(o: &str, r: &str) -> Edit {
        Edit { range: 0..o.len(), original: o.into(), replacement: r.into(), kind: Kind::Grammar }
    }

    #[test]
    fn keeps_numbers_and_names() {
        assert!(!edit(&e("3 bugs", "three bugs"), false));
        assert!(!edit(&e("Maria", "Mary"), false));
        assert!(edit(&e("Wensday", "Wednesday"), false));
        assert!(edit(&e("Their", "They're"), true));
    }
}
