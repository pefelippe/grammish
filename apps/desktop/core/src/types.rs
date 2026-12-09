//! Shapes shared by the gateway, the app and the eval.

use serde::{Deserialize, Serialize};

/// What kind of help a suggestion is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Spelling,
    Grammar,
    Clarity,
    Tone,
}

impl Kind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::Spelling => "spelling",
            Kind::Grammar => "grammar",
            Kind::Clarity => "clarity",
            Kind::Tone => "tone",
        }
    }
}

/// A suggestion, placed in the checked text. `start` and `end` are UTF-16
/// offsets, the unit of UI Automation and JavaScript strings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    pub id: u32,
    pub start: u32,
    pub end: u32,
    pub original: String,
    pub replacement: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub explanation: String,
}

/// A suggestion as a model returns it, before it is placed in the text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RawSuggestion {
    pub original: String,
    pub replacement: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    #[serde(default)]
    pub explanation: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    #[default]
    Neutral,
    Formal,
    Casual,
}

impl Tone {
    pub fn as_str(&self) -> &'static str {
        match self {
            Tone::Neutral => "neutral",
            Tone::Formal => "formal",
            Tone::Casual => "casual",
        }
    }

    pub fn parse(s: &str) -> Tone {
        match s {
            "formal" => Tone::Formal,
            "casual" => Tone::Casual,
            _ => Tone::Neutral,
        }
    }
}

/// The language of the text: checked as English, Brazilian Portuguese, or
/// left for the model to tell when the app could not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lang {
    #[serde(rename = "en")]
    En,
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "auto")]
    Auto,
}

impl Lang {
    pub fn as_str(&self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::PtBr => "pt-BR",
            Lang::Auto => "auto",
        }
    }

    pub fn parse(s: &str) -> Lang {
        match s {
            "en" => Lang::En,
            "pt-BR" | "pt" => Lang::PtBr,
            _ => Lang::Auto,
        }
    }
}

/// Where the text is being written, from the app's executable name. The model
/// gets this instead of the name: a chat is looser than an email.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Chat,
    Email,
    Document,
    Ticket,
    Code,
    Other,
}

impl Category {
    pub fn as_str(&self) -> &'static str {
        match self {
            Category::Chat => "chat",
            Category::Email => "email",
            Category::Document => "document",
            Category::Ticket => "ticket",
            Category::Code => "code",
            Category::Other => "other",
        }
    }

    pub fn from_app(exe: &str) -> Category {
        let exe = exe.to_lowercase();
        let has = |names: &[&str]| names.iter().any(|n| exe.contains(n));
        if has(&["slack", "teams", "discord", "whatsapp", "telegram", "signal", "messenger", "zoom"]) {
            Category::Chat
        } else if has(&["outlook", "thunderbird", "mail", "olk"]) {
            Category::Email
        } else if has(&["winword", "word", "notepad", "wordpad", "notion", "obsidian", "onenote", "pages", "textedit", "libreoffice", "soffice"]) {
            Category::Document
        } else if has(&["jira", "linear", "youtrack"]) {
            Category::Ticket
        } else if has(&["code", "idea", "pycharm", "devenv", "sublime", "vim", "terminal", "cmd", "powershell", "wt.exe"]) {
            Category::Code
        } else {
            Category::Other
        }
    }
}

#[derive(Clone, Debug)]
pub struct CheckRequest {
    pub text: String,
    pub app: String,
    pub lang: Lang,
    pub tone: Tone,
    /// The language explanations are written in: the app's interface language.
    pub explain_in: Lang,
}

#[derive(Clone, Debug)]
pub struct RewriteRequest {
    pub text: String,
    pub app: String,
    pub lang: Lang,
    pub tone: Tone,
    pub explain_in: Lang,
    /// Write the rewrite in this language instead of the text's: a translation.
    pub translate_to: Option<Lang>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Rewrite {
    pub rewrite: String,
    pub summary: String,
}

/// What the person said, to clean up and type where the cursor is.
#[derive(Clone, Debug)]
pub struct DictateRequest {
    pub speech: String,
    pub app: String,
    pub tone: Tone,
    /// Write in this language; None = the language spoken.
    pub write_in: Option<Lang>,
}

#[derive(Clone, Debug)]
pub struct ExplainRequest {
    pub original: String,
    pub replacement: String,
    pub sentence: String,
    pub explain_in: Lang,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_from_app_names() {
        assert_eq!(Category::from_app("slack.exe"), Category::Chat);
        assert_eq!(Category::from_app("OUTLOOK.EXE"), Category::Email);
        assert_eq!(Category::from_app("winword.exe"), Category::Document);
        assert_eq!(Category::from_app("chrome.exe"), Category::Other);
    }

    #[test]
    fn suggestion_json_matches_the_app() {
        let s = Suggestion { id: 0, start: 2, end: 5, original: "has".into(), replacement: "have".into(), kind: Kind::Grammar, explanation: String::new() };
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["type"], "grammar");
    }
}
