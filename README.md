# Grammish

A writing assistant for English and Brazilian Portuguese. It watches the text field you're typing in, in any app, and suggests fixes for spelling and grammar. The AI model runs on your computer: your text never leaves it, and checks work offline. If you prefer, you can use your own Claude, OpenAI or Gemini key instead.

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

## Running the desktop app (Windows, outside WSL)

The app must run natively to see other windows. Copy the repository to a Windows folder: building from `\\wsl$\...` is slow and often fails.

Prerequisites: [Rust](https://rustup.rs) (MSVC toolchain and "Desktop development with C++" from the Visual Studio Build Tools), Node 20+, pnpm, and Git Bash for the fetch scripts.

```powershell
pnpm install
cd apps/desktop
bash scripts/fetch-llama.sh windows   # llama-server + its DLLs into src-tauri/llama/
bash scripts/fetch-dicts.sh           # dictionaries into src-tauri/dicts/
pnpm tauri dev
```

On first run the panel offers to download the model. To use a model server you already run (Ollama, LM Studio, llama-server), set `GRAMMISH_LOCAL_URL=http://127.0.0.1:11434` before starting.

## Tests and eval

```bash
cd apps/desktop/core
cargo test                                   # gateway, diff, protection, cache, store, download, spelling

# The real model server and dictionaries, when you have them:
GRAMMISH_TEST_LLAMA=/path/llama-server GRAMMISH_TEST_MODEL=/path/model.gguf \
GRAMMISH_TEST_DICTS=../src-tauri/dicts cargo test

# The eval: 170 cases through the gateway, against a running llama-server
cargo run --release --bin eval -- --engine http://127.0.0.1:8080 --model qwen3-4b --format b
```

`eval/RESULTS.md` has the measured numbers and the choices they led to. CI compiles the app on Windows and macOS (`check-desktop.yml`) and runs a quick eval on the small model with a precision floor (`eval.yml`).

## Known limitations

- Apps behave differently under UI Automation. Chrome and Edge expose fields better with accessibility turned on (`chrome://accessibility`).
- On macOS the monitor reads fields, but there are no underlines, no applying in the field, and no signed build yet.
- The installer and the bundled `llama-server` aren't code-signed yet.
- The 1.7B model, used below 12 GB of RAM, is noticeably weaker in Portuguese (see `eval/RESULTS.md`).
- Small models don't explain fixes while checking. "Why?" asks for an explanation when you open a suggestion.

## License

Open source under the [MIT](LICENSE) license. The bundled llama.cpp (MIT), the models (Apache-2.0) and the dictionaries keep their own licenses, shipped next to them.
