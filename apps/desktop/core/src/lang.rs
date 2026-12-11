//! Which language a text is in, decided on this computer.

use crate::types::Lang;

/// The language to check the text as: English, Portuguese, or Auto when the
/// text is too short or mixed to tell. None when it is confidently another
/// language: such text is not checked at all.
pub fn detect(text: &str) -> Option<Lang> {
    match whatlang::detect(text) {
        Some(info) if info.is_reliable() => match info.lang() {
            whatlang::Lang::Eng => Some(Lang::En),
            whatlang::Lang::Por => Some(Lang::PtBr),
            _ => None,
        },
        _ => Some(Lang::Auto),
    }
}

/// English or Portuguese, whichever the text looks more like, even when it is
/// too short for [`detect`] to be sure. None below four words, where even a
/// guess is a coin toss ("valeu" reads as English), and for text with no letters.
pub fn guess(text: &str) -> Option<Lang> {
    if text.split_whitespace().count() < 4 {
        return None;
    }
    let detector = whatlang::Detector::with_allowlist(vec![whatlang::Lang::Eng, whatlang::Lang::Por]);
    match detector.detect_lang(text)? {
        whatlang::Lang::Por => Some(Lang::PtBr),
        _ => Some(Lang::En),
    }
}

#[cfg(test)]
mod tests {
    use super::{detect, guess};
    use crate::types::Lang;

    #[test]
    fn detects_language() {
        assert_eq!(detect("I has went to the meeting yesterday and we discussed the new budget."), Some(Lang::En));
        assert_eq!(detect("Ontem eu fui na reunião e a gente discutiu o orçamento novo do projeto."), Some(Lang::PtBr));
        assert_eq!(detect("Ayer fui a la reunión y hablamos sobre el nuevo presupuesto del proyecto."), None);
        assert_eq!(detect("ok thx"), Some(Lang::Auto));
    }

    #[test]
    fn guesses_short_text() {
        assert_eq!(guess("Is this fix ready to go to the client yet?"), Some(Lang::En));
        assert_eq!(guess("Essa correção já tá pronta pro cliente?"), Some(Lang::PtBr));
        assert_eq!(guess("valeu"), None);
        assert_eq!(guess("beleza, vou ver"), None);
    }
}
