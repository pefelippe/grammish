//! Writing the meeting note into an Obsidian vault: plain Markdown files in
//! `<vault>/<folder>/<day>/<HHMM> - <title>.md`. Obsidian needs no API for
//! that; it lists its vaults in obsidian.json, which is where the app finds
//! them.

use super::MeetingNotes;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Vault {
    pub path: String,
    pub name: String,
    /// Obsidian has it open.
    pub open: bool,
}

/// Where Obsidian keeps its list of vaults on this computer.
pub fn config_path() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("obsidian").join("obsidian.json"))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/obsidian/obsidian.json"))
    } else {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/obsidian/obsidian.json"))
    }
}

/// The vaults listed in obsidian.json, the open one first.
pub fn vaults(config: &Path) -> Vec<Vault> {
    let Ok(raw) = std::fs::read_to_string(config) else { return vec![] };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else { return vec![] };
    let mut out: Vec<Vault> = v["vaults"]
        .as_object()
        .map(|m| {
            m.values()
                .filter_map(|e| {
                    let path = e["path"].as_str()?.to_string();
                    let name = path.rsplit(['/', '\\']).find(|s| !s.is_empty()).unwrap_or(&path).to_string();
                    Some(Vault { path, name, open: e["open"].as_bool().unwrap_or(false) })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|v| !v.open);
    out
}

/// A title that is safe as a file name on every system.
pub fn safe_name(title: &str) -> String {
    let cleaned: String = title.chars().map(|c| if "\\/:*?\"<>|#^[]".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let words = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = words.trim_matches(|c: char| c == '.' || c == ' ');
    let short: String = trimmed.chars().take(80).collect();
    if short.is_empty() {
        "Meeting".into()
    } else {
        short.trim_end().to_string()
    }
}

/// When and where the meeting happened, as the note shows it.
#[derive(Clone, Debug)]
pub struct NoteMeta {
    /// "2026-12-08"
    pub date: String,
    /// "14:30"
    pub time: String,
    pub app: String,
    pub duration_ms: u64,
    /// "pt-BR" or "en": the language of the headings.
    pub lang: String,
}

/// A free path for the note: "1430 - Title.md", then "1430 - Title (2).md".
pub fn note_path(vault: &Path, folder: &str, meta: &NoteMeta, title: &str) -> PathBuf {
    let dir = vault.join(safe_name(folder)).join(&meta.date);
    let base = format!("{} - {}", meta.time.replace(':', ""), safe_name(title));
    let mut path = dir.join(format!("{base}.md"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base} ({n}).md"));
        n += 1;
    }
    path
}

fn yaml(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// The note's Markdown, with frontmatter Obsidian can query.
pub fn render(notes: &MeetingNotes, meta: &NoteMeta) -> String {
    let pt = meta.lang == "pt-BR";
    let (summary, decisions, actions, none) = if pt { ("Resumo", "Decisões", "Tarefas", "Nenhuma.") } else { ("Summary", "Decisions", "Action items", "None.") };
    let minutes = (meta.duration_ms + 30_000) / 60_000;
    let mut s = String::new();
    s.push_str("---\n");
    s.push_str(&format!("date: {}\n", meta.date));
    s.push_str(&format!("time: {}\n", yaml(&meta.time)));
    s.push_str(&format!("app: {}\n", yaml(&meta.app)));
    s.push_str(&format!("duration: {minutes} min\n"));
    s.push_str("tags: [meeting]\n");
    s.push_str("---\n\n");
    s.push_str(&format!("# {}\n\n", notes.title.trim()));
    s.push_str(&format!("## {summary}\n\n"));
    list(&mut s, &notes.summary, none);
    s.push_str(&format!("\n## {decisions}\n\n"));
    list(&mut s, &notes.decisions, none);
    s.push_str(&format!("\n## {actions}\n\n"));
    if notes.actions.is_empty() {
        s.push_str(&format!("{none}\n"));
    }
    for a in &notes.actions {
        if a.owner.trim().is_empty() {
            s.push_str(&format!("- [ ] {}\n", a.task.trim()));
        } else {
            s.push_str(&format!("- [ ] {} — **{}**\n", a.task.trim(), a.owner.trim()));
        }
    }
    s
}

fn list(s: &mut String, items: &[String], none: &str) {
    if items.is_empty() {
        s.push_str(&format!("{none}\n"));
    }
    for i in items {
        s.push_str(&format!("- {}\n", i.trim()));
    }
}

/// Writes the note and returns where it went.
pub fn write(vault: &Path, folder: &str, meta: &NoteMeta, notes: &MeetingNotes) -> std::io::Result<PathBuf> {
    if !vault.is_dir() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, format!("the vault folder doesn't exist: {}", vault.display())));
    }
    let path = note_path(vault, folder, meta, &notes.title);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // create_new: never overwrite a note, even in a race.
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
    f.write_all(render(notes, meta).as_bytes())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meeting::Action;

    fn meta() -> NoteMeta {
        NoteMeta { date: "2026-12-08".into(), time: "14:30".into(), app: "Zoom".into(), duration_ms: 42 * 60_000, lang: "pt-BR".into() }
    }

    fn notes() -> MeetingNotes {
        MeetingNotes {
            title: "Planejamento: Q1/2027?".into(),
            summary: vec!["Revisamos o orçamento.".into()],
            decisions: vec![],
            actions: vec![Action { task: "Enviar proposta".into(), owner: "Ana".into() }, Action { task: "Marcar demo".into(), owner: String::new() }],
        }
    }

    #[test]
    fn reads_the_vault_list() {
        let dir = std::env::temp_dir().join(format!("grammish-obs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = dir.join("obsidian.json");
        std::fs::write(&cfg, r#"{"vaults":{"a":{"path":"C:\\Users\\x\\Work","ts":1},"b":{"path":"C:\\Users\\x\\OneDrive\\Obsidian Vault","ts":2,"open":true}}}"#).unwrap();
        let v = vaults(&cfg);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].name, "Obsidian Vault");
        assert!(v[0].open);
        assert_eq!(v[1].name, "Work");
        assert!(vaults(&dir.join("missing.json")).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn makes_safe_names() {
        assert_eq!(safe_name("Planejamento: Q1/2027?"), "Planejamento Q1 2027");
        assert_eq!(safe_name("  ...  "), "Meeting");
        assert_eq!(safe_name(&"a".repeat(200)).len(), 80);
    }

    #[test]
    fn renders_markdown() {
        let md = render(&notes(), &meta());
        assert!(md.starts_with("---\ndate: 2026-12-08\ntime: \"14:30\"\napp: \"Zoom\"\nduration: 42 min\ntags: [meeting]\n---\n"));
        assert!(md.contains("# Planejamento: Q1/2027?\n"));
        assert!(md.contains("## Resumo\n\n- Revisamos o orçamento.\n"));
        assert!(md.contains("## Decisões\n\nNenhuma.\n"));
        assert!(md.contains("- [ ] Enviar proposta — **Ana**\n- [ ] Marcar demo\n"));
    }

    #[test]
    fn writes_into_the_day_folder_without_overwriting() {
        let vault = std::env::temp_dir().join(format!("grammish-vault-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&vault);
        std::fs::create_dir_all(&vault).unwrap();
        let a = write(&vault, "Meeting Notes", &meta(), &notes()).unwrap();
        let b = write(&vault, "Meeting Notes", &meta(), &notes()).unwrap();
        assert_eq!(a, vault.join("Meeting Notes").join("2026-12-08").join("1430 - Planejamento Q1 2027.md"));
        assert_eq!(b, vault.join("Meeting Notes").join("2026-12-08").join("1430 - Planejamento Q1 2027 (2).md"));
        assert!(write(&vault.join("nope"), "Meeting Notes", &meta(), &notes()).is_err());
        std::fs::remove_dir_all(vault).unwrap();
    }
}
