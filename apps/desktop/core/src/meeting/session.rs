//! One meeting while it happens. The app pushes audio in; out come live
//! captions (a partial line rewritten every few hundred milliseconds, then
//! the final one), suggested answers, and a journal of the finished lines.
//!
//! Two workers: the live one transcribes with the small model, finals first
//! (they settle a caption), then the newest partial; the notes one
//! transcribes each finished phrase again with the bigger model and writes
//! it to the journal. The audio stays in memory.

use super::transcript::{clean, is_echo, is_question, read_journal, Header, Journal, Line, Speaker};
use super::vad::{Segmenter, VadConfig, VadEvent};
use super::whisper::WhisperServer;
use super::{language_of, whisper_lang, Answer, AnswerRequest, NotesRequest};
use crate::ai::{AiError, Gateway};
use crate::types::Lang;
use serde::Serialize;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Caption {
    /// Stable while the line is being rewritten: "others-12".
    pub id: String,
    pub speaker: Speaker,
    pub text: String,
    /// False while the person is still talking.
    #[serde(rename = "final")]
    pub is_final: bool,
    pub start_ms: u64,
}

/// What the session tells the app.
pub trait Events: Send + Sync + 'static {
    fn caption(&self, c: &Caption);
    /// A caption that turned out to be noise or echo: remove it.
    fn discard(&self, id: &str);
    fn answer(&self, a: &Answer);
    /// The transcription model is loading, or failing.
    fn problem(&self, message: &str);
}

pub struct SessionConfig {
    pub journal: PathBuf,
    pub header: Header,
    pub live: Arc<WhisperServer>,
    /// The bigger model for the notes; None to keep the live text.
    pub notes: Option<Arc<WhisperServer>>,
    pub gateway: Arc<Gateway>,
    /// Names and words to spell right.
    pub vocabulary: String,
    /// The meeting's language, for the transcription; None finds it:
    /// Portuguese or English, decided after a few phrases agree.
    pub lang: Option<Lang>,
    /// The likelier of the two until the meeting says (the app's language).
    pub hint: Lang,
    /// The language of the suggested answers; None uses the meeting's.
    pub answer_lang: Option<Lang>,
    /// Suggest answers to questions from the others.
    pub answers: bool,
    pub web: bool,
    pub background: String,
}

struct Final {
    id: u64,
    speaker: Speaker,
    start_ms: u64,
    end_ms: u64,
    samples: Vec<f32>,
}

struct Partial {
    id: u64,
    speaker: Speaker,
    start_ms: u64,
    samples: Vec<f32>,
}

struct Shared {
    segmenters: Mutex<[Segmenter; 2]>,
    finals: Mutex<VecDeque<Final>>,
    partials: Mutex<[Option<Partial>; 2]>,
    /// Ids already settled, so a late partial doesn't bring a line back.
    settled: Mutex<[u64; 2]>,
    wake: Notify,
    stopping: AtomicBool,
    /// The meeting's language once known: set, or found by `votes`.
    lang: Mutex<Option<Lang>>,
    /// The language each long enough phrase was heard in, while not known.
    votes: Mutex<Vec<Lang>>,
    /// Final lines so far, for answers and the language.
    lines: Mutex<Vec<Line>>,
    answering: AtomicBool,
    cancel: CancellationToken,
}

fn slot(s: Speaker) -> usize {
    match s {
        Speaker::Me => 0,
        Speaker::Others => 1,
    }
}

fn caption_id(s: Speaker, id: u64) -> String {
    match s {
        Speaker::Me => format!("me-{id}"),
        Speaker::Others => format!("others-{id}"),
    }
}

#[derive(Clone)]
pub struct Pusher {
    shared: Arc<Shared>,
}

impl Pusher {
    pub fn push(&self, speaker: Speaker, samples: &[f32]) {
        push(&self.shared, speaker, samples);
    }
}

fn push(shared: &Shared, speaker: Speaker, samples: &[f32]) {
    let events = shared.segmenters.lock().unwrap()[slot(speaker)].push(samples);
    take(shared, speaker, events);
}

fn take(shared: &Shared, speaker: Speaker, events: Vec<VadEvent>) {
    if events.is_empty() {
        return;
    }
    for e in events {
        match e {
            VadEvent::Partial { id, start_ms, samples } => {
                shared.partials.lock().unwrap()[slot(speaker)] = Some(Partial { id, speaker, start_ms, samples });
            }
            VadEvent::Final { id, start_ms, end_ms, samples } => {
                let mut p = shared.partials.lock().unwrap();
                if p[slot(speaker)].as_ref().is_some_and(|x| x.id == id) {
                    p[slot(speaker)] = None;
                }
                shared.finals.lock().unwrap().push_back(Final { id, speaker, start_ms, end_ms, samples });
            }
            VadEvent::Discard { id } => {
                shared.settled.lock().unwrap()[slot(speaker)] = id;
                shared.finals.lock().unwrap().push_back(Final { id, speaker, start_ms: 0, end_ms: 0, samples: vec![] });
            }
        }
    }
    shared.wake.notify_one();
}

pub struct Session {
    shared: Arc<Shared>,
    cfg: Arc<SessionConfig>,
    events: Arc<dyn Events>,
    live: tokio::task::JoinHandle<()>,
    notes: tokio::task::JoinHandle<std::io::Result<Journal>>,
}

impl Session {
    pub fn start(cfg: SessionConfig, events: Arc<dyn Events>) -> std::io::Result<Session> {
        let journal = Journal::create(&cfg.journal, &cfg.header)?;
        let shared = Arc::new(Shared {
            segmenters: Mutex::new([Segmenter::new(VadConfig::default()), Segmenter::new(VadConfig::default())]),
            finals: Mutex::new(VecDeque::new()),
            partials: Mutex::new([None, None]),
            settled: Mutex::new([0, 0]),
            wake: Notify::new(),
            stopping: AtomicBool::new(false),
            lang: Mutex::new(cfg.lang),
            votes: Mutex::new(Vec::new()),
            lines: Mutex::new(Vec::new()),
            answering: AtomicBool::new(false),
            cancel: CancellationToken::new(),
        });
        let cfg = Arc::new(cfg);
        let (to_notes, from_live) = tokio::sync::mpsc::unbounded_channel::<(Line, Vec<f32>)>();
        let live = tokio::spawn(live_worker(shared.clone(), cfg.clone(), events.clone(), to_notes));
        let notes = tokio::spawn(notes_worker(shared.clone(), cfg.clone(), journal, from_live));
        Ok(Session { shared, cfg, events, live, notes })
    }

    /// 16 kHz mono audio from one side of the call.
    pub fn push(&self, speaker: Speaker, samples: &[f32]) {
        push(&self.shared, speaker, samples);
    }

    /// A handle that feeds audio from another thread.
    pub fn pusher(&self) -> Pusher {
        Pusher { shared: self.shared.clone() }
    }

    /// Suggests an answer to the last thing the others said, now.
    pub fn answer_last(&self) -> bool {
        let last = self.shared.lines.lock().unwrap().iter().rev().find(|l| l.speaker == Speaker::Others).cloned();
        let Some(line) = last else { return false };
        ask(self.shared.clone(), self.cfg.clone(), self.events.clone(), line);
        true
    }

    /// Ends the meeting: the last phrase is closed, the queues drain, and
    /// the journal is finished. Returns its path.
    pub async fn stop(self, duration_ms: u64) -> std::io::Result<PathBuf> {
        for speaker in [Speaker::Me, Speaker::Others] {
            let events = self.shared.segmenters.lock().unwrap()[slot(speaker)].flush();
            take(&self.shared, speaker, events);
        }
        self.shared.stopping.store(true, Ordering::SeqCst);
        self.shared.wake.notify_one();
        let _ = self.live.await;
        let mut journal = self.notes.await.map_err(std::io::Error::other)??;
        self.shared.cancel.cancel();
        journal.end(duration_ms)?;
        Ok(journal.path().to_path_buf())
    }

    /// Stops answering and transcribing at once, as on quit.
    pub fn abort(&self) {
        self.shared.cancel.cancel();
        self.shared.stopping.store(true, Ordering::SeqCst);
        self.shared.wake.notify_one();
    }
}

enum Job {
    Final(Final),
    Partial(Partial),
}

fn next_job(shared: &Shared) -> Option<Job> {
    {
        // The others first: a phrase of yours that echoes theirs is told
        // apart better once theirs is known.
        let mut f = shared.finals.lock().unwrap();
        let pick = f.iter().position(|x| x.speaker == Speaker::Others).or(if f.is_empty() { None } else { Some(0) });
        if let Some(i) = pick {
            return f.remove(i).map(Job::Final);
        }
    }
    if shared.stopping.load(Ordering::SeqCst) {
        return None;
    }
    let mut p = shared.partials.lock().unwrap();
    let pick = if p[1].is_some() { 1 } else { 0 };
    p[pick].take().map(Job::Partial)
}

async fn live_worker(shared: Arc<Shared>, cfg: Arc<SessionConfig>, events: Arc<dyn Events>, to_notes: tokio::sync::mpsc::UnboundedSender<(Line, Vec<f32>)>) {
    let mut warned = false;
    loop {
        let Some(job) = next_job(&shared) else {
            if shared.stopping.load(Ordering::SeqCst) {
                return;
            }
            tokio::select! {
                _ = shared.wake.notified() => {}
                _ = tokio::time::sleep(Duration::from_millis(200)) => {}
            }
            continue;
        };
        let locked = *shared.lang.lock().unwrap();
        let lang = whisper_lang(Some(guess(&shared, &cfg)));
        match job {
            Job::Partial(p) => {
                if shared.settled.lock().unwrap()[slot(p.speaker)] >= p.id {
                    continue;
                }
                match cfg.live.transcribe(&p.samples, lang, &cfg.vocabulary).await {
                    Ok(text) => {
                        warned = false;
                        // The final may have settled it while we waited.
                        if shared.settled.lock().unwrap()[slot(p.speaker)] >= p.id {
                            continue;
                        }
                        if let Some(text) = clean(&text) {
                            events.caption(&Caption { id: caption_id(p.speaker, p.id), speaker: p.speaker, text, is_final: false, start_ms: p.start_ms });
                        }
                    }
                    Err(e) => report(&events, &e, &mut warned).await,
                }
            }
            Job::Final(f) => {
                if f.samples.is_empty() {
                    events.discard(&caption_id(f.speaker, f.id));
                    continue;
                }
                let text = loop {
                    let heard = match locked {
                        Some(_) => cfg.live.transcribe(&f.samples, lang, &cfg.vocabulary).await,
                        None => detect_and_transcribe(&shared, &cfg, &f.samples).await,
                    };
                    match heard {
                        Ok(t) => {
                            warned = false;
                            break Some(t);
                        }
                        Err(AiError::ModelLoading) if !shared.cancel.is_cancelled() => report(&events, &AiError::ModelLoading, &mut warned).await,
                        Err(e) => {
                            report(&events, &e, &mut warned).await;
                            break None;
                        }
                    }
                };
                {
                    let mut s = shared.settled.lock().unwrap();
                    s[slot(f.speaker)] = s[slot(f.speaker)].max(f.id);
                }
                let id = caption_id(f.speaker, f.id);
                let Some(text) = text.as_deref().and_then(clean) else {
                    events.discard(&id);
                    continue;
                };
                let line = Line { start_ms: f.start_ms, end_ms: f.end_ms, speaker: f.speaker, text: text.clone() };
                let echo = f.speaker == Speaker::Me && {
                    let lines = shared.lines.lock().unwrap();
                    let others: Vec<Line> = lines.iter().rev().take(20).filter(|l| l.speaker == Speaker::Others).cloned().collect();
                    is_echo(&line, &others)
                };
                if echo {
                    events.discard(&id);
                    continue;
                }
                events.caption(&Caption { id, speaker: f.speaker, text, is_final: true, start_ms: f.start_ms });
                {
                    let mut lines = shared.lines.lock().unwrap();
                    lines.push(line.clone());
                }
                if cfg.answers && is_question(&line) {
                    ask(shared.clone(), cfg.clone(), events.clone(), line.clone());
                }
                let _ = to_notes.send((line, f.samples));
            }
        }
    }
}

async fn report(events: &Arc<dyn Events>, e: &AiError, warned: &mut bool) {
    if !*warned {
        events.problem(&match e {
            AiError::ModelLoading => "loading".to_string(),
            other => other.to_string(),
        });
        *warned = true;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
}

/// Suggests an answer to a question, one at a time.
fn ask(shared: Arc<Shared>, cfg: Arc<SessionConfig>, events: Arc<dyn Events>, question: Line) {
    if shared.answering.swap(true, Ordering::SeqCst) {
        return;
    }
    tokio::spawn(async move {
        let recent: Vec<Line> = {
            let lines = shared.lines.lock().unwrap();
            lines.iter().filter(|l| l.end_ms + 180_000 >= question.end_ms).cloned().collect()
        };
        let lang = cfg.answer_lang.or(*shared.lang.lock().unwrap()).unwrap_or(Lang::Auto);
        let req = AnswerRequest { recent, question: question.text.clone(), background: cfg.background.clone(), lang, web: cfg.web };
        match cfg.gateway.answer(&req, &shared.cancel).await {
            Ok(a) => events.answer(&a),
            Err(e) => tracing::warn!("answer: {e}"),
        }
        shared.answering.store(false, Ordering::SeqCst);
    });
}

/// Phrases shorter than this don't vote on the meeting's language: the model
/// guesses wrong too often on them.
const VOTE_MIN_SAMPLES: usize = 2 * super::audio::RATE as usize;
/// This many phrases in a row in one language settle it.
const VOTES_TO_SETTLE: usize = 3;

/// The language to transcribe in: the meeting's once known, else the last
/// one heard, else the hint.
fn guess(shared: &Shared, cfg: &SessionConfig) -> Lang {
    shared.lang.lock().unwrap().or_else(|| shared.votes.lock().unwrap().last().copied()).unwrap_or(cfg.hint)
}

/// While the meeting's language isn't known: lets the model find it, and if
/// it decoded in neither Portuguese nor English (it does, on short phrases),
/// transcribes again in the likelier of the two.
async fn detect_and_transcribe(shared: &Shared, cfg: &SessionConfig, samples: &[f32]) -> Result<String, AiError> {
    let heard = cfg.live.transcribe_detect(samples, &cfg.vocabulary).await?;
    let lang = heard.lang.or(heard.likelier).unwrap_or_else(|| guess(shared, cfg));
    if samples.len() >= VOTE_MIN_SAMPLES {
        vote(shared, lang);
    }
    if heard.lang.is_some() {
        return Ok(heard.text);
    }
    cfg.live.transcribe(samples, whisper_lang(Some(lang)), &cfg.vocabulary).await
}

fn vote(shared: &Shared, lang: Lang) {
    let mut votes = shared.votes.lock().unwrap();
    votes.push(lang);
    if let Some(l) = settled(&votes) {
        *shared.lang.lock().unwrap() = Some(l);
    }
}

/// The language the last phrases agree on, if they do.
fn settled(votes: &[Lang]) -> Option<Lang> {
    let last = votes.len().checked_sub(VOTES_TO_SETTLE).map(|i| &votes[i..])?;
    last.iter().all(|l| *l == last[0]).then_some(last[0])
}

/// Finished phrases waiting for the notes model beyond this use the live
/// text, so a slow computer still ends the meeting on time.
const NOTES_BACKLOG: usize = 12;

async fn notes_worker(shared: Arc<Shared>, cfg: Arc<SessionConfig>, mut journal: Journal, mut rx: tokio::sync::mpsc::UnboundedReceiver<(Line, Vec<f32>)>) -> std::io::Result<Journal> {
    while let Some((mut line, samples)) = rx.recv().await {
        if let Some(notes) = cfg.notes.as_ref().filter(|_| rx.len() < NOTES_BACKLOG && !shared.cancel.is_cancelled()) {
            let lang = whisper_lang(Some(guess(&shared, &cfg)));
            if let Ok(Some(text)) = notes.transcribe(&samples, lang, &cfg.vocabulary).await.map(|t| clean(&t)) {
                line.text = text;
            }
        }
        journal.append(&line)?;
    }
    Ok(journal)
}

/// When and how the note is written.
pub struct NoteTarget {
    pub vault: PathBuf,
    pub folder: String,
    /// Used when the meeting's language isn't clear.
    pub fallback_lang: Lang,
    /// The note's language whatever the meeting's; None follows the meeting.
    pub force_lang: Option<Lang>,
}

/// Turns a finished journal into the Obsidian note, then deletes the
/// journal. None when nobody said anything (no note). On error the journal
/// stays, to try again later.
pub async fn write_note(journal: &Path, gateway: &Gateway, target: &NoteTarget, cancel: &CancellationToken) -> Result<Option<PathBuf>, String> {
    let rec = read_journal(journal).map_err(|e| e.to_string())?;
    // Your lines that only repeat the others' (speakers, no headphones).
    let others: Vec<Line> = rec.lines.iter().filter(|l| l.speaker == Speaker::Others).cloned().collect();
    let lines: Vec<Line> = rec.lines.iter().filter(|l| l.speaker == Speaker::Others || !is_echo(l, &others)).cloned().collect();
    let lang = target.force_lang.unwrap_or_else(|| match rec.header.lang.as_str() {
        "en" => Lang::En,
        "pt-BR" => Lang::PtBr,
        _ => language_of(&lines).unwrap_or(target.fallback_lang),
    });
    if lines.is_empty() {
        let _ = std::fs::remove_file(journal);
        return Ok(None);
    }
    let notes = gateway.notes(&NotesRequest { lines, title_hint: rec.header.title.clone(), lang }, cancel).await.map_err(|e| e.to_string())?;
    let (date, time) = rec.header.started.split_once('T').unwrap_or((rec.header.started.as_str(), "00:00"));
    let meta = super::obsidian::NoteMeta { date: date.into(), time: time.chars().take(5).collect(), app: rec.header.app.clone(), duration_ms: rec.duration_ms, lang: lang.as_str().into() };
    let path = super::obsidian::write(&target.vault, &target.folder, &meta, &notes).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(journal);
    Ok(Some(path))
}

/// Journals left by meetings whose note wasn't written (a crash, no model).
pub fn pending_journals(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jsonl")).collect();
    out.sort();
    out
}

/// Local time now, "2026-12-08T14:30".
pub fn local_now() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_phrases_in_a_row_settle_the_language() {
        use Lang::{En, PtBr};
        assert_eq!(settled(&[PtBr, PtBr]), None);
        assert_eq!(settled(&[PtBr, En, PtBr]), None);
        assert_eq!(settled(&[En, PtBr, PtBr, PtBr]), Some(PtBr));
    }
    use crate::meeting::whisper::WhisperConfig;

    #[derive(Default)]
    struct Recorder {
        log: Mutex<Vec<String>>,
    }

    impl Events for Recorder {
        fn caption(&self, c: &Caption) {
            self.log.lock().unwrap().push(format!("{} {} {}", if c.is_final { "final" } else { "partial" }, c.id, c.text));
        }
        fn discard(&self, id: &str) {
            self.log.lock().unwrap().push(format!("discard {id}"));
        }
        fn answer(&self, a: &Answer) {
            self.log.lock().unwrap().push(format!("answer {}", a.answer));
        }
        fn problem(&self, m: &str) {
            self.log.lock().unwrap().push(format!("problem {m}"));
        }
    }

    fn tone(ms: u32) -> Vec<f32> {
        (0..16 * ms).map(|i| 0.2 * ((i as f32) * 0.07).sin()).collect()
    }

    fn config(dir: &Path, bin: &str, model: &str) -> SessionConfig {
        let live = Arc::new(WhisperServer::new(WhisperConfig { binary: bin.into(), model: model.into(), model_id: "t".into(), threads: 4, log_file: None }));
        SessionConfig {
            journal: dir.join("m.jsonl"),
            header: Header { title: "Zoom".into(), app: "zoom.exe".into(), started: "2026-12-08T14:30".into(), lang: String::new() },
            live,
            notes: None,
            gateway: Arc::new(Gateway::new(None)),
            vocabulary: String::new(),
            lang: Some(Lang::En),
            hint: Lang::En,
            answer_lang: None,
            answers: false,
            web: false,
            background: String::new(),
        }
    }

    /// Without a transcription server the session still ends cleanly, says
    /// why nothing was transcribed, and leaves an empty journal.
    #[tokio::test]
    async fn ends_cleanly_without_a_server() {
        let dir = std::env::temp_dir().join(format!("grammish-session-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let rec = Arc::new(Recorder::default());
        let s = Session::start(config(&dir, "/nonexistent/whisper-server", "/nonexistent/m.bin"), rec.clone()).unwrap();
        s.push(Speaker::Others, &vec![0.0; 16 * 500]);
        s.push(Speaker::Others, &tone(1500));
        s.push(Speaker::Others, &vec![0.0; 16 * 1000]);
        let path = tokio::time::timeout(Duration::from_secs(10), s.stop(3000)).await.unwrap().unwrap();
        let log = rec.log.lock().unwrap().clone();
        assert!(log.iter().any(|l| l.starts_with("problem ")), "{log:?}");
        assert!(log.iter().any(|l| l == "discard others-1"), "{log:?}");
        let r = read_journal(&path).unwrap();
        assert!(r.lines.is_empty());
        assert_eq!(r.duration_ms, 3000);
        // Nobody spoke: no note, and the journal is gone.
        let target = NoteTarget { vault: dir.clone(), folder: "Meeting Notes".into(), fallback_lang: Lang::En, force_lang: None };
        assert_eq!(write_note(&path, &Gateway::new(None), &target, &CancellationToken::new()).await, Ok(None));
        assert!(!path.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// With GRAMMISH_TEST_WHISPER, GRAMMISH_TEST_WHISPER_MODEL and
    /// GRAMMISH_TEST_WAV set: the clip played as the others' side, in real
    /// time, shows partial captions before the final one, and measures how
    /// long the first words take.
    #[tokio::test(flavor = "multi_thread")]
    async fn live_captions_from_a_real_server() {
        let (Ok(bin), Ok(model), Ok(wav_path)) = (std::env::var("GRAMMISH_TEST_WHISPER"), std::env::var("GRAMMISH_TEST_WHISPER_MODEL"), std::env::var("GRAMMISH_TEST_WAV")) else { return };
        let dir = std::env::temp_dir().join(format!("grammish-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = config(&dir, &bin, &model);
        while !cfg.live.is_ready() {
            let _ = cfg.live.ensure_started();
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let rec = Arc::new(Recorder::default());
        let s = Session::start(cfg, rec.clone()).unwrap();
        let bytes = std::fs::read(wav_path).unwrap();
        let samples: Vec<f32> = bytes[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        s.push(Speaker::Others, &vec![0.0; 16 * 300]);
        let started = std::time::Instant::now();
        let mut first: Option<u128> = None;
        for block in samples.chunks(1600) {
            s.push(Speaker::Others, block);
            tokio::time::sleep(Duration::from_millis(100)).await;
            if first.is_none() && rec.log.lock().unwrap().iter().any(|l| l.starts_with("partial")) {
                first = Some(started.elapsed().as_millis());
            }
        }
        s.push(Speaker::Others, &vec![0.0; 16 * 1000]);
        let path = s.stop(12_000).await.unwrap();
        let log = rec.log.lock().unwrap().clone();
        eprintln!("first partial after {first:?} ms of audio\n{}", log.join("\n"));
        assert!(log.iter().any(|l| l.starts_with("partial")));
        assert!(log.iter().any(|l| l.starts_with("final")));
        assert!(!read_journal(&path).unwrap().lines.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
