//! The gateway's meeting tasks: notes from a transcript (part by part, then
//! merged, so an hour fits a small model's context) and a suggested answer
//! to a question someone just asked.

use super::transcript::{chunks, render};
use super::{Answer, AnswerRequest, MeetingNotes, NotesRequest};
use crate::ai::context::estimate_tokens;
use crate::ai::engines::{extract_json, ModelSize};
use crate::ai::{AiError, Gateway};
use crate::prompts;
use crate::types::Lang;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// Partial notes merged per call.
const MERGE_GROUP: usize = 4;
/// Transcript per call for cloud models, in characters (about 20k tokens).
const LARGE_CHUNK_CHARS: usize = 60_000;
/// Nobody waits on the notes: a full part on a small CPU takes minutes.
const NOTES_DEADLINE: Duration = Duration::from_secs(600);

fn out_lang(lang: Lang) -> Lang {
    if lang == Lang::Auto {
        Lang::En
    } else {
        lang
    }
}

fn tidy(mut n: MeetingNotes, title_hint: &str) -> MeetingNotes {
    n.title = n.title.trim().trim_matches('"').to_string();
    if n.title.is_empty() {
        n.title = title_hint.to_string();
    }
    n.summary.retain(|s| !s.trim().is_empty());
    n.decisions.retain(|s| !s.trim().is_empty());
    n.actions.retain(|a| !a.task.trim().is_empty());
    n
}

impl Gateway {
    /// Notes for a whole meeting. Long meetings go in parts; the parts'
    /// notes are merged a few at a time until one is left.
    pub async fn notes(&self, req: &NotesRequest, cancel: &CancellationToken) -> Result<MeetingNotes, AiError> {
        let engine = self.engine()?;
        let lang = out_lang(req.lang);
        if req.lines.is_empty() {
            return Ok(MeetingNotes { title: req.title_hint.clone(), ..Default::default() });
        }
        let pack = prompts::notes();
        let max_chars = match engine.size() {
            ModelSize::Large => LARGE_CHUNK_CHARS,
            ModelSize::Small => pack.budget.sentence_max_tokens as usize * 3,
        };
        let mut partials: Vec<MeetingNotes> = Vec::new();
        for part in chunks(&req.lines, max_chars) {
            let transcript = render(&part);
            let user = pack.user(&[("language", lang.as_str()), ("meeting", &req.title_hint), ("transcript", &transcript)]);
            let v = self.ask_within(engine.as_ref(), pack, "notes", lang, user, estimate_tokens(&transcript), NOTES_DEADLINE, cancel).await?;
            partials.push(serde_json::from_value(v).map_err(|e| AiError::BadOutput(e.to_string()))?);
        }
        let merge = prompts::notes_merge();
        while partials.len() > 1 {
            let mut next = Vec::new();
            for group in partials.chunks(MERGE_GROUP) {
                if group.len() == 1 {
                    next.push(group[0].clone());
                    continue;
                }
                let json = serde_json::to_string_pretty(group).unwrap_or_default();
                let user = merge.user(&[("language", lang.as_str()), ("meeting", &req.title_hint), ("partials", &json)]);
                let v = self.ask_within(engine.as_ref(), merge, "notes", lang, user, estimate_tokens(&json), NOTES_DEADLINE, cancel).await?;
                next.push(serde_json::from_value(v).map_err(|e| AiError::BadOutput(e.to_string()))?);
            }
            partials = next;
        }
        Ok(tidy(partials.pop().unwrap_or_default(), &req.title_hint))
    }

    /// A short answer the person can say to a question just asked. With
    /// `web` and an engine that can search (the person's Claude key), it
    /// searches first and returns the sources.
    pub async fn answer(&self, req: &AnswerRequest, cancel: &CancellationToken) -> Result<Answer, AiError> {
        let engine = self.engine()?;
        let lang = out_lang(req.lang);
        let pack = prompts::answer();
        let transcript = render(&req.recent);
        let user = pack.user(&[("language", lang.as_str()), ("background", &req.background), ("transcript", &transcript), ("question", &req.question)]);
        if req.web && engine.can_search() {
            let (text, sources) = tokio::select! {
                r = engine.search(prompts::ANSWER_WITH_SEARCH, &user) => r?,
                _ = cancel.cancelled() => return Err(AiError::Cancelled),
            };
            // In case the model answered in JSON anyway.
            let answer = extract_json(&text).and_then(|v| v["answer"].as_str().map(String::from)).unwrap_or(text).trim().to_string();
            if answer.is_empty() {
                return Err(AiError::BadOutput("empty answer".into()));
            }
            return Ok(Answer { question: req.question.clone(), answer, sources, searched: true });
        }
        let v = self.ask(engine.as_ref(), pack, "answer", lang, user, estimate_tokens(&req.question), cancel).await?;
        let answer = v["answer"].as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).ok_or_else(|| AiError::BadOutput("no answer".into()))?;
        Ok(Answer { question: req.question.clone(), answer, sources: vec![], searched: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::engines::{Capabilities, Engine, GenOutput, GenRequest, Health};
    use crate::meeting::{Line, Speaker};
    use async_trait::async_trait;
    use std::sync::{Arc, Mutex};

    /// Answers each call from a list, and keeps what it was asked.
    struct Scripted {
        answers: Mutex<Vec<String>>,
        asked: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl Engine for Scripted {
        fn id(&self) -> &str {
            "test"
        }
        fn model(&self) -> &str {
            "test"
        }
        fn size(&self) -> ModelSize {
            ModelSize::Small
        }
        fn remote(&self) -> bool {
            false
        }
        async fn capabilities(&self) -> Capabilities {
            Capabilities::default()
        }
        async fn generate(&self, req: &GenRequest, _: &CancellationToken) -> Result<GenOutput, AiError> {
            self.asked.lock().unwrap().push(req.messages.last().unwrap().content.clone());
            let text = self.answers.lock().unwrap().remove(0);
            Ok(GenOutput { text, ..Default::default() })
        }
        async fn tokenize(&self, _: &str) -> Option<u32> {
            None
        }
        async fn health(&self) -> Health {
            Health::Ok
        }
    }

    fn scripted(answers: &[&str]) -> Arc<Scripted> {
        Arc::new(Scripted { answers: Mutex::new(answers.iter().map(|s| s.to_string()).collect()), asked: Mutex::new(vec![]) })
    }

    fn lines(n: usize) -> Vec<Line> {
        (0..n).map(|i| Line { start_ms: i as u64 * 10_000, end_ms: i as u64 * 10_000 + 9000, speaker: Speaker::Others, text: format!("Ponto {i} da reunião, {}", "bla ".repeat(200)) }).collect()
    }

    #[tokio::test]
    async fn short_meeting_takes_one_call() {
        let e = scripted(&[r#"{"title":"Orçamento","summary":["Revisamos o orçamento."],"decisions":[],"actions":[{"task":"Enviar proposta","owner":"Ana"}]}"#]);
        let gw = Gateway::new(Some(e.clone()));
        let n = gw.notes(&NotesRequest { lines: lines(2), title_hint: "Zoom".into(), lang: Lang::PtBr }, &CancellationToken::new()).await.unwrap();
        assert_eq!(n.title, "Orçamento");
        assert_eq!(n.actions[0].owner, "Ana");
        let asked = e.asked.lock().unwrap();
        assert_eq!(asked.len(), 1);
        assert!(asked[0].contains("<language>pt-BR</language>"));
        assert!(asked[0].contains("[00:10] Others: Ponto 1"));
    }

    #[tokio::test]
    async fn long_meeting_goes_in_parts_then_merges() {
        let part = r#"{"title":"Parte","summary":["x"],"decisions":[],"actions":[]}"#;
        let merged = r#"{"title":"Planejamento","summary":["tudo"],"decisions":["Lançar em março"],"actions":[]}"#;
        // 30 lines of ~840 chars at 5400 chars a part: 5 parts; 4 merged
        // into one, then that one with the fifth.
        let e = scripted(&[part, part, part, part, part, merged, merged]);
        let gw = Gateway::new(Some(e.clone()));
        let n = gw.notes(&NotesRequest { lines: lines(30), title_hint: "Zoom".into(), lang: Lang::PtBr }, &CancellationToken::new()).await.unwrap();
        assert_eq!(n.title, "Planejamento");
        assert_eq!(n.decisions, vec!["Lançar em março"]);
        let asked = e.asked.lock().unwrap();
        assert_eq!(asked.len(), 7);
        assert!(asked[5].contains("<partials>"));
    }

    #[tokio::test]
    async fn empty_meeting_needs_no_model() {
        let gw = Gateway::new(None);
        let n = gw.notes(&NotesRequest { lines: vec![], title_hint: "Meet".into(), lang: Lang::En }, &CancellationToken::new()).await;
        assert!(matches!(n, Err(AiError::Unavailable(_))));
        let gw = Gateway::new(Some(scripted(&[])));
        let n = gw.notes(&NotesRequest { lines: vec![], title_hint: "Meet".into(), lang: Lang::En }, &CancellationToken::new()).await.unwrap();
        assert_eq!(n.title, "Meet");
    }

    /// The real local model (GRAMMISH_TEST_LLAMA and GRAMMISH_TEST_MODEL, as in
    /// local::server): notes for a 10-minute pt-BR meeting, timed per call.
    #[tokio::test(flavor = "multi_thread")]
    async fn notes_with_a_real_model() {
        use crate::local::server::{LocalServer, ServerConfig};
        let (Ok(bin), Ok(model)) = (std::env::var("GRAMMISH_TEST_LLAMA"), std::env::var("GRAMMISH_TEST_MODEL")) else { return };
        let s = Arc::new(LocalServer::new(ServerConfig { binary: bin.into(), model: model.into(), model_id: "test".into(), threads: crate::local::catalog::threads(), ctx: 4096, sleep_after_secs: 600, log_file: None }));
        let started = std::time::Instant::now();
        while !s.is_ready() {
            let _ = s.ensure_started();
            assert!(started.elapsed() < std::time::Duration::from_secs(180), "{}", s.last_error());
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        // About 10 minutes of talk: each line ~12 s apart.
        let lines: Vec<Line> = include_str!("fixtures/reuniao-pt.txt")
            .lines()
            .filter_map(|l| l.split_once(": "))
            .enumerate()
            .map(|(i, (who, text))| Line { start_ms: i as u64 * 12_000, end_ms: i as u64 * 12_000 + 10_000, speaker: if who == "Me" { Speaker::Me } else { Speaker::Others }, text: text.into() })
            .collect();
        let gw = Gateway::new(Some(s));
        let t = std::time::Instant::now();
        let n = gw.notes(&NotesRequest { lines, title_hint: "Zoom".into(), lang: Lang::PtBr }, &CancellationToken::new()).await.unwrap();
        let calls: Vec<String> = gw.log.recent(10).iter().map(|r| format!("{} {} ms ({} in, {} out)", r.task, r.ms, r.prompt_tokens, r.completion_tokens)).collect();
        eprintln!("{} ms in all\n{}\n{}", t.elapsed().as_millis(), calls.join("\n"), serde_json::to_string_pretty(&n).unwrap());
        assert!(!n.summary.is_empty());
    }

    #[tokio::test]
    async fn answers_from_the_conversation() {
        let e = scripted(&[r#"{"answer":"Tem sim: o Salesforce faz isso pelo Flow."}"#]);
        let gw = Gateway::new(Some(e.clone()));
        let req = AnswerRequest {
            recent: lines(1),
            question: "Vocês sabem se o Salesforce tem isso?".into(),
            background: "Vendemos integrações com CRM.".into(),
            lang: Lang::PtBr,
            web: true, // this engine can't search: answers from the context
        };
        let a = gw.answer(&req, &CancellationToken::new()).await.unwrap();
        assert!(!a.searched);
        assert!(a.answer.starts_with("Tem sim"));
        assert!(e.asked.lock().unwrap()[0].contains("<question>Vocês sabem se o Salesforce tem isso?</question>"));
    }
}
