# Developing Grammish

## Layout

```
apps/desktop/          Tauri v2 app
  src/                 React/TS UI: panel, settings, overlay and popover
  src-tauri/           Rust app: text monitor (UI Automation, Accessibility), overlay, settings, model server
  core/                grammish-core, no Tauri: AI gateway, engines, prompts, spelling, local store, eval
  scripts/             fetch the pinned llama.cpp build and the Hunspell dictionaries
apps/web/              Next.js landing page
docs/plano-local.md    the plan for running 100% locally, phase by phase
```

## How it works

- **Monitor** (`src-tauri/src/monitor/`): reads the focused field through UI Automation on Windows (Accessibility API on macOS). It skips password fields, read-only content and Grammish's own windows. Above 6000 characters it reads only the paragraph at the caret.
- **Checker** (`src-tauri/src/checker.rs`): waits for a 900 ms pause, detects the language on the computer (`en`, `pt-BR`, or `auto` for short text) and skips other languages. Spelling marks from the dictionaries show at once; the model's answer replaces them.
- **Gateway** (`core/src/ai/gateway.rs`): the only way into the AI, with `check`, `rewrite`, `explain` and `status`.
  - Small models check one sentence per call and return it corrected. The suggestions come from a word diff (`ai/diff.rs`), with UTF-16 offsets.
  - Only new or edited sentences reach the model (`ai/cache.rs`).
  - Links, emails, @mentions, code, numbers and your own words go to the model as markers, and an answer that loses one is dropped (`ai/protect.rs`).
  - Corrections that rewrite the sentence, or change numbers or names, are dropped (`ai/guard.rs`).
  - One call runs at a time, with deadlines. An engine that keeps failing gets a 30 s rest.
- **Engines** (`core/src/ai/engines/`):
  - the model on this computer, through an OpenAI-compatible API;
  - your own Claude, OpenAI or Gemini key, called directly from the app, never through a Grammish server.
- **Model on this computer** (`core/src/local/`):
  - The app ships llama.cpp's `llama-server` (build b13007) and starts it on a random local port with a random key. It restarts the server after a crash and stops it with the app (a Job Object on Windows). The server unloads the model after 15 idle minutes.
  - The model is downloaded once on first run, with resume and a SHA-256 check: Qwen3 4B (Q4_K_M, 2.5 GB) with 12 GB of RAM or more, Qwen3 1.7B (Q4_K_M, 1.3 GB) below that.
- **Prompts** (`core/src/prompts/`): one pack per task (`correct`, `rewrite`, `explain`). Each has a version, variants by model size and language, few-shot examples and an output schema. The text you write is always treated as data, never as instructions.
- **Spelling** (`core/src/spell.rs`): Hunspell dictionaries, en-US (SCOWL) and pt-BR (VERO), each shipped with its license. A check takes about 40 ms. Spelling-only mode turns the model off.
- **Yours** (`core/src/store.rs`, SQLite in the app's data folder):
  - a personal dictionary, whose words are never marked;
  - a change dismissed 3 times stops appearing;
  - per-app off;
  - a call log of counts and timings only;
  - an audit of applied fixes, with hashes and no text.
- **Applying a fix** (Windows): underlines over the text and a popover. Accept selects the words through UI Automation, re-checks that the focus is still in that field, and types the fix with `SendInput`, so Ctrl+Z undoes it.
- **Kill switch:** Ctrl+Alt+G, or the tray menu, pauses everything.
- **Meetings** (`core/src/meeting/`, `src-tauri/src/meeting/`, plan in `docs/plano-reunioes.md`):
  - *Finding a call* (`detect.rs`, Windows): the privacy settings in the registry (`CapabilityAccessManager\ConsentStore\microphone`) list the apps using the microphone. A call app on that list (Zoom, Teams, Slack, Webex…) is a call. A browser counts only with a meeting tab open (Meet, Teams, Zoom web). Recording starts after two polls (about 4 s), and ends when the call app has been off the microphone for 60 s.
  - *Capture* (`capture.rs`, cpal): the microphone is "You". The computer's sound, through WASAPI loopback, is "Others". Both are mixed down to 16 kHz mono in memory. Off Windows, only the microphone is captured.
  - *Speech* (`vad.rs`): a loudness detector with an adaptive noise floor. It sends a partial every 400 ms while someone speaks, and closes the phrase after 500 ms of silence or 12 s of speech.
  - *Transcription* (`whisper.rs`): two bundled `whisper-server` processes (whisper.cpp b5907), each on a random port on 127.0.0.1, killed with the app. Whisper base (60 MB) writes the live captions, and partials are dropped when a newer one is waiting. Whisper small (190 MB, 2 threads) transcribes each finished phrase again for the notes. whisper-server has no API key option.
  - *Captions* (`session.rs`): the captions window shows the last lines, and a partial is rewritten in place. A line from your microphone that repeats what the others just said is speaker echo and is dropped. Whisper's filler for silence ("Obrigado.", "Thank you.") is dropped too.
  - *Notes* (`notes.rs`, packs `notes` and `notes_merge`): the transcript goes to the gateway in parts of about 1800 tokens on the local model. The notes of the parts are then merged, 4 at a time.
  - *Obsidian* (`obsidian.rs`): the vault comes from Settings, or from the vault Obsidian has open, read from `obsidian.json`. The note goes to `<vault>/<folder>/<YYYY-MM-DD>/<HHMM> - <title>.md`, with frontmatter, and an existing note is never overwritten. `recent_notes` lists the newest notes for the panel's Meetings tab, and "Connect Obsidian" picks the vault folder with `tauri-plugin-dialog`, called from Rust (`meeting_pick_vault`), so the webview gets no dialog permission.
  - *What is kept*: the audio stays in memory. The transcript is a journal in the app's data folder (`meetings/*.jsonl`) and is deleted once the note is written. A journal left by a crash, or by a missing model, is written later.
  - *Answers* (pack `answer`): when one of the others asks something, the gateway suggests a short reply. It uses the last 3 minutes of the conversation and what the person wrote in Settings. With Claude as the provider and web search on, Claude's web search tool runs first, and the sources come back with the answer.

## Running the desktop app (Windows, outside WSL)

The app must run natively to see other windows. Copy the repository to a Windows folder: building from `\\wsl$\...` is slow and often fails.

Prerequisites: [Rust](https://rustup.rs) (MSVC toolchain and "Desktop development with C++" from the Visual Studio Build Tools), Node 20+, pnpm, and Git Bash for the fetch scripts.

```powershell
pnpm install
cd apps/desktop
bash scripts/fetch-llama.sh windows   # llama-server + its DLLs into src-tauri/llama/
bash scripts/fetch-dicts.sh           # dictionaries into src-tauri/dicts/
bash scripts/fetch-whisper.sh windows # whisper-server + its DLLs into src-tauri/whisper/
pnpm tauri dev
```

On first run the panel offers to download the model. To use a model server you already run (Ollama, LM Studio, llama-server), set `GRAMMISH_LOCAL_URL=http://127.0.0.1:11434` before starting.

## Tests and eval

```bash
cd apps/desktop/core
cargo test                                   # gateway, diff, protection, cache, store, download, spelling, meetings

# The real model server and dictionaries, when you have them:
GRAMMISH_TEST_LLAMA=/path/llama-server GRAMMISH_TEST_MODEL=/path/model.gguf \
GRAMMISH_TEST_DICTS=../src-tauri/dicts cargo test

# Meetings with the real whisper-server (scripts/fetch-whisper.sh linux) and a model
# (ggml-base-q5_1.bin): one transcription, and live captions from a 16 kHz mono WAV
# played in real time.
GRAMMISH_TEST_WHISPER=../src-tauri/whisper/whisper-server GRAMMISH_TEST_WHISPER_MODEL=/path/ggml-base-q5_1.bin \
GRAMMISH_TEST_WAV=/path/speech.wav cargo test --lib meeting -- --nocapture

# The eval: 170 cases through the gateway, against a running llama-server
cargo run --release --bin eval -- --engine http://127.0.0.1:8080 --model qwen3-4b --format b
```

`eval/RESULTS.md` has the measured numbers and the choices they led to. CI compiles the app on Windows and macOS (`check-desktop.yml`) and runs a quick eval on the small model with a precision floor (`eval.yml`).


## Releasing

- **A full release** (Rust changed, or a new installer): bump `version` in `apps/desktop/src-tauri/tauri.conf.json` and push to main. `release-desktop.yml` builds the NSIS installer, tags `v<version>` and publishes it; installed apps update themselves. There is no tag to push: the workflow makes it, on main, so the Rust build cache carries over between releases.
- **An interface-only change** (`apps/desktop/src`): just push to main. `release-ui.yml` builds the UI, signs it with the updater's key and uploads it to the rolling `ui` release, in about two minutes. Installed apps of that version pick it up within six hours or at the next start, without a restart (`src-tauri/src/ui_update.rs`). It only publishes while `src-tauri` and `core` are unchanged since `v<version>`; otherwise the change waits for the next full release. Settings → About shows "Interface updated (<commit>)" when one is in use.
