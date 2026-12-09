//! The meeting's transcript: who said what and when, kept in a journal file
//! while the meeting goes on (so a crash doesn't lose it) and deleted once
//! the note is written.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Speaker {
    /// The microphone: the person using Grammish.
    Me,
    /// The computer's sound: everyone else in the call.
    Others,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub start_ms: u64,
    pub end_ms: u64,
    pub speaker: Speaker,
    pub text: String,
}

/// The first line of a journal: what the meeting is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Header {
    pub title: String,
    pub app: String,
    /// Local start time, "2026-12-08T14:30".
    pub started: String,
    /// "en", "pt-BR" or "" when not known.
    #[serde(default)]
    pub lang: String,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Entry {
    Header(Header),
    Line(Line),
    End { ms: u64 },
}

/// An append-only file of the meeting so far.
pub struct Journal {
    path: PathBuf,
    file: std::fs::File,
}

impl Journal {
    pub fn create(path: &Path, header: &Header) -> std::io::Result<Journal> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
        let mut j = Journal { path: path.to_path_buf(), file };
        j.write(&Entry::Header(header.clone()))?;
        Ok(j)
    }

    fn write(&mut self, e: &Entry) -> std::io::Result<()> {
        let mut s = serde_json::to_string(e).map_err(std::io::Error::other)?;
        s.push('\n');
        self.file.write_all(s.as_bytes())?;
        self.file.flush()
    }

    pub fn append(&mut self, line: &Line) -> std::io::Result<()> {
        self.write(&Entry::Line(line.clone()))
    }

    pub fn end(&mut self, ms: u64) -> std::io::Result<()> {
        self.write(&Entry::End { ms })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// A journal read back: its header, its lines in time order, and how long
/// the meeting lasted.
#[derive(Clone, Debug, PartialEq)]
pub struct Recorded {
    pub header: Header,
    pub lines: Vec<Line>,
    pub duration_ms: u64,
}

pub fn read_journal(path: &Path) -> std::io::Result<Recorded> {
    let f = std::fs::File::open(path)?;
    let mut header = None;
    let mut lines = Vec::new();
    let mut end = 0;
    for l in std::io::BufReader::new(f).lines() {
        // A line cut by a crash is skipped.
        let Ok(e) = serde_json::from_str::<Entry>(&l?) else { continue };
        match e {
            Entry::Header(h) => header = Some(h),
            Entry::Line(l) => lines.push(l),
            Entry::End { ms } => end = ms,
        }
    }
    let header = header.ok_or_else(|| std::io::Error::other("journal without a header"))?;
    lines.sort_by_key(|l| l.start_ms);
    let duration_ms = end.max(lines.last().map_or(0, |l| l.end_ms));
    Ok(Recorded { header, lines, duration_ms })
}

fn clock(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// Lines as the model reads them: "[03:12] Others: …".
pub fn render(lines: &[Line]) -> String {
    let mut out = String::new();
    for l in lines {
        let who = match l.speaker {
            Speaker::Me => "Me",
            Speaker::Others => "Others",
        };
        out.push_str(&format!("[{}] {}: {}\n", clock(l.start_ms), who, l.text.trim()));
    }
    out
}

/// Splits the lines into parts of at most `max_chars` rendered characters,
/// never inside a line.
pub fn chunks(lines: &[Line], max_chars: usize) -> Vec<Vec<Line>> {
    let mut out: Vec<Vec<Line>> = Vec::new();
    let mut cur: Vec<Line> = Vec::new();
    let mut size = 0;
    for l in lines {
        let n = l.text.chars().count() + 16;
        if !cur.is_empty() && size + n > max_chars {
            out.push(std::mem::take(&mut cur));
            size = 0;
        }
        size += n;
        cur.push(l.clone());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// What whisper writes for silence, music or noise, in the languages the
/// app supports. A line that is only this is dropped.
const HALLUCINATIONS: [&str; 14] = [
    "obrigado",
    "obrigada",
    "obrigado por assistir",
    "legendas pela comunidade amara.org",
    "tchau",
    "thank you",
    "thanks for watching",
    "thank you for watching",
    "you",
    "bye",
    "[música]",
    "[music]",
    "[blank_audio]",
    "[silêncio]",
];

fn normalize(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric() || c.is_whitespace() || *c == '[' || *c == ']' || *c == '.').collect::<String>().trim().trim_end_matches('.').to_lowercase()
}

/// Cleans whisper's text: trims, drops bracketed sound tags and known
/// filler. None when nothing is left.
pub fn clean(text: &str) -> Option<String> {
    let mut out = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.is_empty() || !out.chars().any(char::is_alphanumeric) {
        return None;
    }
    let n = normalize(&out);
    if HALLUCINATIONS.iter().any(|h| normalize(h) == n) {
        return None;
    }
    Some(out)
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect()
}

/// True when a microphone line is the speakers' sound picked up again (no
/// headphones): it overlaps in time with what the others said and shares
/// most of its words.
pub fn is_echo(mic: &Line, others: &[Line]) -> bool {
    let mine = words(&mic.text);
    if mine.is_empty() {
        return false;
    }
    let near: Vec<String> = others
        .iter()
        .filter(|o| o.start_ms <= mic.end_ms + 1500 && o.end_ms + 1500 >= mic.start_ms)
        .flat_map(|o| words(&o.text))
        .collect();
    if near.is_empty() {
        return false;
    }
    let shared = mine.iter().filter(|w| near.contains(w)).count();
    shared * 10 >= mine.len() * 6
}

const QUESTION_STARTS: [&str; 30] = [
    "o que", "qual", "quais", "quando", "onde", "como", "por que", "porque", "quanto", "quantos", "quem", "vocês sabem", "você sabe", "vc sabe", "alguém sabe",
    "dá pra", "da pra", "tem como", "what", "which", "when", "where", "how", "why", "who", "do you", "does", "can you", "is there", "are there",
];

/// A line from the others that asks something: ends with "?" or opens like
/// a question, and has a few words.
pub fn is_question(line: &Line) -> bool {
    if line.speaker != Speaker::Others {
        return false;
    }
    let t = line.text.trim();
    if words(t).len() < 4 {
        return false;
    }
    if t.ends_with('?') {
        return true;
    }
    let lower = t.to_lowercase();
    QUESTION_STARTS.iter().any(|q| lower.starts_with(q) && lower[q.len()..].starts_with(' '))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: u64, speaker: Speaker, text: &str) -> Line {
        Line { start_ms: start, end_ms: start + 2000, speaker, text: text.into() }
    }

    #[test]
    fn journal_round_trip_survives_a_cut_line() {
        let dir = std::env::temp_dir().join(format!("grammish-journal-{}", std::process::id()));
        let path = dir.join("m.jsonl");
        let _ = std::fs::remove_file(&path);
        let h = Header { title: "Weekly".into(), app: "zoom.exe".into(), started: "2026-12-08T14:30".into(), lang: String::new() };
        let mut j = Journal::create(&path, &h).unwrap();
        j.append(&line(5000, Speaker::Others, "second")).unwrap();
        j.append(&line(1000, Speaker::Me, "first")).unwrap();
        std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"{\"t\":\"line\",\"sta").unwrap();
        let r = read_journal(&path).unwrap();
        assert_eq!(r.header, h);
        assert_eq!(r.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["first", "second"]);
        assert_eq!(r.duration_ms, 7000);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn renders_and_chunks() {
        let lines = vec![line(0, Speaker::Me, "Oi, tudo bem?"), line(65_000, Speaker::Others, "Tudo, vamos começar.")];
        assert_eq!(render(&lines), "[00:00] Me: Oi, tudo bem?\n[01:05] Others: Tudo, vamos começar.\n");
        let many: Vec<Line> = (0..10).map(|i| line(i * 1000, Speaker::Others, &"x".repeat(84))).collect();
        let parts = chunks(&many, 300);
        assert_eq!(parts.len(), 4);
        assert!(parts.iter().all(|p| !p.is_empty()));
        assert_eq!(parts.iter().map(Vec::len).sum::<usize>(), 10);
    }

    #[test]
    fn cleans_whisper_filler() {
        assert_eq!(clean(" [Música] "), None);
        assert_eq!(clean("Obrigado."), None);
        assert_eq!(clean("Thank you."), None);
        assert_eq!(clean("(risos) Vamos lá, pessoal."), Some("Vamos lá, pessoal.".into()));
        assert_eq!(clean("Obrigado pela apresentação, Ana."), Some("Obrigado pela apresentação, Ana.".into()));
    }

    #[test]
    fn spots_echo_from_the_speakers() {
        let others = vec![line(1000, Speaker::Others, "Vamos revisar o orçamento do trimestre agora")];
        assert!(is_echo(&line(1300, Speaker::Me, "revisar o orçamento do trimestre"), &others));
        assert!(!is_echo(&line(1300, Speaker::Me, "Concordo, mas antes quero falar do prazo"), &others));
        assert!(!is_echo(&line(60_000, Speaker::Me, "revisar o orçamento do trimestre"), &others));
    }

    #[test]
    fn spots_questions_from_others() {
        assert!(is_question(&line(0, Speaker::Others, "Vocês sabem se o Salesforce tem isso?")));
        assert!(is_question(&line(0, Speaker::Others, "Como a gente integraria com o ERP de vocês")));
        assert!(is_question(&line(0, Speaker::Others, "Does it support single sign-on")));
        assert!(!is_question(&line(0, Speaker::Others, "Certo?")));
        assert!(!is_question(&line(0, Speaker::Me, "Vocês sabem se o Salesforce tem isso?")));
        assert!(!is_question(&line(0, Speaker::Others, "Comoção geral aqui no escritório hoje")));
    }
}
