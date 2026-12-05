# Grammish

An English writing assistant that watches the text field you're typing in, in any app, and suggests corrections using LLMs (Claude, OpenAI, Gemini).

## Layout

```
apps/desktop/    Tauri v2 app: React/TS UI, Rust core (text monitor, local settings)
apps/web/        Next.js: landing page, user dashboard, admin, app connection page
services/api/    Go API + Postgres: anonymous installs, providers, /v1/check, /v1/rewrite, usage, admin
```

## Phases

1. ✅ **Passive monitor:** the app reads the focused field through UI Automation (Windows), waits for typing to stop and shows suggestions in a panel.
2. ✅ **Full API:** accounts (argon2id), sessions, Postgres with migrations, Claude/OpenAI/Gemini, per-user provider and model choice, bring-your-own key (BYOK) encrypted with AES-GCM, usage and cost logging, a checks-per-minute limit, admin endpoints.
3. ✅ **Web + account-free app:** landing page with download, admin (usage, installs, providers with a Test button). The app has no login: on first run it registers as an anonymous install and keeps tone, provider, model and your own key on the computer.
4. Overlay with underlines in the fields, and apply a suggestion in one click.
5. Signed installers (Windows/macOS), auto-update and the macOS monitor.

## Running the backend (API + Postgres + web)

### With Docker

```bash
cp .env.example .env     # fill in GRAMMISH_ENCRYPTION_KEY (openssl rand -hex 32) and your email in GRAMMISH_ADMIN_EMAILS
docker compose up --build
```

- Web: http://localhost:3000. The admin lives at `/login`: create the account with the email from `GRAMMISH_ADMIN_EMAILS` (only those emails can sign up).
- API: http://localhost:8787.
- Provider keys: in `.env` (`ANTHROPIC_API_KEY`...) or on the Admin page, which takes precedence.

### Without Docker

Requires Go 1.26+, Node 20+, pnpm and a Postgres.

```bash
# API
cd services/api
export DATABASE_URL=postgres://grammish:grammish@localhost:5432/grammish?sslmode=disable
export GRAMMISH_ENCRYPTION_KEY=$(openssl rand -hex 32)   # keep it: without it the saved keys can't be read
export GRAMMISH_ADMIN_EMAILS=you@example.com
export ANTHROPIC_API_KEY=...                             # or: ant auth login
go run .                                                 # applies the migrations and listens on :8787

# Web (another terminal)
cd apps/web
cp .env.example .env.local
pnpm dev                                                 # http://localhost:3000
```

### API variables

| Variable | Default | Purpose |
|---|---|---|
| `DATABASE_URL` | `postgres://grammish:grammish@localhost:5432/grammish` | Postgres |
| `GRAMMISH_ENCRYPTION_KEY` | required | 64 hex chars (32 bytes); encrypts the saved API keys |
| `GRAMMISH_ADMIN_EMAILS` | empty | The only emails that can sign up; all are admins |
| `GRAMMISH_WEB_URL` | `http://localhost:3000` | Public site URL |
| `GRAMMISH_DAILY_LIMIT` | `500` | Free checks per install per day on the service keys (0 = no limit). No daily limit with your own key |
| `GRAMMISH_TRUST_PROXY` | empty | `1` behind a reverse proxy, to limit new installs by the `X-Forwarded-For` IP |
| `GRAMMISH_WEB_ORIGINS` | same as `GRAMMISH_WEB_URL` | Origins allowed by CORS (comma-separated) |
| `ANTHROPIC_API_KEY` / `OPENAI_API_KEY` / `GEMINI_API_KEY` | empty | Service key when the admin hasn't saved one |
| `GRAMMISH_ADDR` | `:8787` | Port |

## Desktop app (on Windows, outside WSL)

The app must run natively to see other windows, so it doesn't run in Docker. Copy the repository to a Windows folder: building from `\\wsl$\...` is slow and often fails.

Prerequisites: [Rust](https://rustup.rs) (MSVC toolchain + "Desktop development with C++" from Visual Studio Build Tools), Node 20+ and pnpm.

```powershell
pnpm install
cd apps/desktop
$env:GRAMMISH_API_URL = "http://localhost:8787"   # WSL2 forwards localhost to Windows
pnpm tauri dev
```

There's no login: the app starts working right away. Write in English in Notepad, Slack or Chrome. The gear opens the settings (tone, provider, model, your own key). For a production build, set `GRAMMISH_API_URL` before `pnpm tauri build`: the value is baked into the app.

## How it works

- **Monitor** (`apps/desktop/src-tauri/src/monitor/windows.rs`): every 400ms it reads the focused element through UI Automation. It skips password fields, read-only content and Grammish's own window. Above 6000 characters, it sends only the paragraph at the cursor.
- **Checker** (`checker.rs`): 900ms debounce, skips text that isn't English (local detection with `whatlang`), cancels the check in flight when you start typing again, and calls `POST /v1/check` with the tone, provider and model from the settings.
- **Install** (`client.rs` + `services/api/installs.go`): on the first call the app does `POST /v1/installs` and stores the token in `install.json`; settings live in `settings.json`, in the app's config folder. New installs are limited per IP; each install has a per-minute and per-day limit.
- **Routing** (`services/api/providers.go`): the provider and model the app asks for, or the admin's default. If the app sends its own key (`X-Provider-Key` header), it's used for that call only, never saved or logged, cost recorded as $0 and no daily limit; otherwise the service key saved in the admin; otherwise the environment variable.
- **Offsets** (`services/api/check.go`): the model returns the original span and the fix. The API finds each span and computes positions in UTF-16, the unit used by UI Automation and JavaScript.
- **Languages:** English and Brazilian Portuguese. The app detects the language locally (`en`, `pt-BR`, or `auto` for short texts, when the AI decides) and doesn't send other languages. Explanations come in the app's interface language (English or Portuguese, matching the computer or chosen in the settings).
- **Rules** (`services/api/prompts/check.md` and `rewrite.md`): what to flag and what not to, the rules for each tone, the format of explanations, and the user's text always treated as data, never as instructions. Tags in the text are escaped before sending. The same files apply to Claude, OpenAI and Gemini, all with JSON schema output.
- **Tones** (neutral, formal, casual): chosen in the app and sent with every `/v1/check` and `/v1/rewrite` call.
- **Rewrite** (`POST /v1/rewrite`): rewrites the whole text in the chosen tone, keeping facts, structure and length. In the app, a "Rewrite as …" button below the text.
- **Test provider** (admin, Test button): runs a real check with the service key and shows latency and suggestions, or the provider's error (key rejected, model not found, rate limit).

## Tests

```bash
cd services/api
go test ./...                                   # unit
go test -tags integration ./...                 # the whole API against a real Postgres (downloaded automatically, no Docker)
```

## Known limitations

- Apps behave differently under UI Automation. Chrome/Edge expose fields better with accessibility turned on (`chrome://accessibility`).
- "Copy fix" only copies the correction; applying it directly in the field comes in phase 4.
- The desktop token lives in a file; moving it to the system vault (Credential Manager/Keychain) is a planned improvement.
- The checks-per-minute limit is in memory: it holds for a single API instance.
- OpenAI and Gemini prices start at 0: fill them in on the Admin page for cost estimates to work.
- The macOS monitor is still a stub.

## License

Open source under the [MIT](LICENSE) license. Free, no account: download, open and write.
