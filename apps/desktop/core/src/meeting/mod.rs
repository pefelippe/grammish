//! Meetings: the audio turned into captions and a transcript, the notes the
//! model writes from it, the note in Obsidian, and suggested answers to
//! questions. Nothing here touches the sound card or windows: the app feeds
//! samples in and shows what comes out.

pub mod audio;
pub mod notes;
pub mod obsidian;
pub mod session;
pub mod transcript;
pub mod vad;
pub mod whisper;

use crate::types::Lang;
use serde::{Deserialize, Serialize};
pub use transcript::{Line, Speaker};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Action {
    pub task: String,
    /// Who does it, when someone said so; else empty.
    #[serde(default)]
    pub owner: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MeetingNotes {
    pub title: String,
    #[serde(default)]
    pub summary: Vec<String>,
    #[serde(default)]
    pub decisions: Vec<String>,
    #[serde(default)]
    pub actions: Vec<Action>,
}

#[derive(Clone, Debug)]
pub struct NotesRequest {
    pub lines: Vec<Line>,
    /// The window title or app, for a title when nothing better comes up.
    pub title_hint: String,
    /// The language to write the notes in.
    pub lang: Lang,
}

#[derive(Clone, Debug)]
pub struct AnswerRequest {
    /// The last few minutes of the conversation.
    pub recent: Vec<Line>,
    pub question: String,
    /// What the person wrote about their work, products and clients.
    pub background: String,
    pub lang: Lang,
    /// Search the web, when the engine can (the person's own cloud key).
    pub web: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Answer {
    pub question: String,
    pub answer: String,
    pub sources: Vec<Source>,
    /// The answer used a web search.
    pub searched: bool,
}

/// The language most of the meeting was spoken in, when it is clear.
pub fn language_of(lines: &[Line]) -> Option<Lang> {
    let text: String = lines.iter().take(80).map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ");
    match crate::lang::detect(&text) {
        Some(Lang::En) => Some(Lang::En),
        Some(Lang::PtBr) => Some(Lang::PtBr),
        _ => None,
    }
}

/// whisper's language code for a language.
pub fn whisper_lang(lang: Option<Lang>) -> &'static str {
    match lang {
        Some(Lang::En) => "en",
        Some(Lang::PtBr) => "pt",
        _ => "auto",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_meeting_language() {
        let l = |t: &str| Line { start_ms: 0, end_ms: 1, speaker: Speaker::Others, text: t.into() };
        assert_eq!(language_of(&[l("Bom dia, pessoal, vamos começar a reunião de planejamento do trimestre.")]), Some(Lang::PtBr));
        assert_eq!(language_of(&[l("Good morning everyone, thank you for joining. Today we will go through the budget for the next quarter and the hiring plan.")]), Some(Lang::En));
        assert_eq!(language_of(&[l("ok")]), None);
        assert_eq!(whisper_lang(Some(Lang::PtBr)), "pt");
        assert_eq!(whisper_lang(None), "auto");
    }
}
