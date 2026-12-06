//! Spelling with Hunspell dictionaries (en-US, pt-BR): instant, before any
//! model call, and the only check left in spelling-only mode.

use crate::ai::protect;
use crate::offsets::utf16_len;
use crate::types::{Kind, Lang, Suggestion};
use spellbook::Dictionary;
use std::path::Path;

pub struct Speller {
    en: Option<Dictionary>,
    pt: Option<Dictionary>,
}

fn load(dir: &Path, name: &str) -> Option<Dictionary> {
    let aff = std::fs::read_to_string(dir.join(format!("{name}.aff"))).ok()?;
    let dic = std::fs::read_to_string(dir.join(format!("{name}.dic"))).ok()?;
    match Dictionary::new(&aff, &dic) {
        Ok(d) => Some(d),
        Err(e) => {
            tracing::warn!("dictionary {name}: {e}");
            None
        }
    }
}

impl Speller {
    /// Loads en_US and pt_BR (.aff and .dic) from `dir`; missing ones are skipped.
    pub fn load(dir: &Path) -> Speller {
        Speller { en: load(dir, "en_US"), pt: load(dir, "pt_BR") }
    }

    pub fn is_empty(&self) -> bool {
        self.en.is_none() && self.pt.is_none()
    }

    /// True when the word is spelled right for the language. With Auto, a
    /// word is wrong only when neither dictionary knows it.
    fn known(&self, word: &str, lang: Lang) -> bool {
        let ok = |d: &Option<Dictionary>| d.as_ref().map_or(true, |d| d.check(word));
        match lang {
            Lang::En => ok(&self.en),
            Lang::PtBr => ok(&self.pt),
            Lang::Auto => self.en.as_ref().is_some_and(|d| d.check(word)) || self.pt.as_ref().is_some_and(|d| d.check(word)) || self.is_empty(),
        }
    }

    fn suggest(&self, word: &str, lang: Lang) -> Option<String> {
        let mut out = Vec::new();
        let d = match lang {
            Lang::PtBr => self.pt.as_ref(),
            _ => self.en.as_ref().or(self.pt.as_ref()),
        }?;
        d.suggest(word, &mut out);
        // Typos drop letters more often than they add them: among the
        // closest candidates, prefer one that only adds letters.
        let lower = word.to_lowercase();
        let score = |c: &String| {
            let cl = c.to_lowercase();
            // Only a missing accent ("codigo" → "código"): the best candidate.
            if fold(&cl) == fold(&lower) {
                return 0;
            }
            // Splitting a word in two ("bud jet") is rarely what was meant.
            let split = usize::from(cl.contains([' ', '-']) && !lower.contains([' ', '-'])) * 3;
            crate::ai::diff::levenshtein(&lower, &cl) * 2 + split - usize::from(is_subsequence(&lower, &cl))
        };
        out.into_iter().enumerate().min_by_key(|(i, c)| (score(c), *i)).map(|(_, c)| c)
    }

    /// Misspelled words in `text`, each with the dictionary's first
    /// suggestion. Skips protected spans (links, code, numbers), acronyms,
    /// and the person's words. The last word counts too: the checker only
    /// runs after a pause, so it is no longer being typed.
    pub fn check(&self, text: &str, lang: Lang, words: &[String]) -> Vec<Suggestion> {
        if self.is_empty() {
            return vec![];
        }
        let protected = protect::find(text, words);
        let mut out = Vec::new();
        for (start, word) in split_words(text) {
            let end = start + word.len();
            if protected.iter().any(|r| start < r.end && r.start < end) {
                continue;
            }
            let letters = word.chars().filter(|c| c.is_alphabetic()).count();
            let upper_after_first = word.chars().skip(1).any(char::is_uppercase);
            if letters < 2 || upper_after_first || words.iter().any(|w| w.eq_ignore_ascii_case(word)) || self.known(word, lang) {
                continue;
            }
            let Some(replacement) = self.suggest(word, lang) else { continue };
            if replacement == word {
                continue;
            }
            out.push(Suggestion {
                id: out.len() as u32,
                start: utf16_len(&text[..start]),
                end: utf16_len(&text[..end]),
                original: word.to_string(),
                replacement,
                kind: Kind::Spelling,
                explanation: String::new(),
            });
        }
        out
    }
}

/// Without accents, for comparing "codigo" with "código".
fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

fn is_subsequence(short: &str, long: &str) -> bool {
    let mut it = long.chars();
    short.chars().all(|c| it.any(|l| l == c))
}

/// Words with their byte offsets: letters, with inner apostrophes and hyphens.
fn split_words(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (i, &(pos, c)) in chars.iter().enumerate() {
        let inner = matches!(c, '\'' | '’' | '-') && start.is_some() && chars.get(i + 1).is_some_and(|&(_, n)| n.is_alphabetic());
        if c.is_alphabetic() || inner {
            start.get_or_insert(pos);
        } else if let Some(s) = start.take() {
            out.push((s, &text[s..pos]));
        }
    }
    if let Some(s) = start {
        out.push((s, &text[s..]));
    }
    out
}

/// Spelling and model suggestions together: where both touch the same
/// words, the model's wins. Renumbered in text order.
pub fn merge(spell: Vec<Suggestion>, model: Vec<Suggestion>) -> Vec<Suggestion> {
    let mut all: Vec<Suggestion> = spell.into_iter().filter(|s| !model.iter().any(|m| s.start < m.end && m.start < s.end)).collect();
    all.extend(model);
    all.sort_by_key(|s| s.start);
    for (i, s) in all.iter_mut().enumerate() {
        s.id = i as u32;
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_words() {
        let w: Vec<&str> = split_words("It's a well-known fato, né?").into_iter().map(|(_, w)| w).collect();
        assert_eq!(w, vec!["It's", "a", "well-known", "fato", "né"]);
    }

    /// Needs the dictionaries: GRAMMISH_TEST_DICTS=<folder with en_US.* and pt_BR.*>.
    #[test]
    fn flags_misspellings_fast() {
        let Ok(dir) = std::env::var("GRAMMISH_TEST_DICTS") else { return };
        let t = std::time::Instant::now();
        let s = Speller::load(Path::new(&dir));
        eprintln!("load: {:?}", t.elapsed());
        let t = std::time::Instant::now();
        let en = s.check("We discused the new budjet with @ana at https://x.io today.", Lang::En, &[]);
        let pt = s.check("Encontrei um erro no codigo de pagamento hoje.", Lang::PtBr, &[]);
        eprintln!("check: {:?}", t.elapsed());
        assert!(t.elapsed().as_millis() < 100);
        let got: Vec<_> = en.iter().map(|x| (x.original.as_str(), x.replacement.as_str())).collect();
        assert_eq!(got, vec![("discused", "discussed"), ("budjet", "budget")]);
        assert_eq!(pt[0].original, "codigo");
        assert_eq!(pt[0].replacement, "código");
        assert!(s.check("Ask Grammish about NASA and teh plan.", Lang::En, &["Grammish".into()]).iter().all(|x| x.original == "teh"));
    }

    #[test]
    fn model_wins_on_overlap() {
        let mk = |start, end, r: &str| Suggestion { id: 9, start, end, original: String::new(), replacement: r.into(), kind: Kind::Spelling, explanation: String::new() };
        let m = merge(vec![mk(0, 3, "a"), mk(10, 12, "b")], vec![mk(2, 6, "c")]);
        assert_eq!(m.iter().map(|s| s.replacement.as_str()).collect::<Vec<_>>(), vec!["c", "b"]);
        assert_eq!(m[1].id, 1);
    }
}
