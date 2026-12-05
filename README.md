# Grammish

Assistente de escrita em inglês que observa o campo de texto onde você está digitando, em qualquer app, e sugere correções usando LLMs (Claude, OpenAI, Gemini).

## Estrutura

```
apps/desktop/    App Tauri v2: UI em React/TS, núcleo em Rust (monitor de texto, configurações locais)
apps/web/        Next.js: landing, painel do usuário, admin, página de conexão do app
services/api/    API em Go + Postgres: instalações anônimas, provedores, /v1/check, /v1/rewrite, uso, admin
```

## Fases

1. ✅ **Monitor passivo:** o app lê o campo focado via UI Automation (Windows), espera a digitação parar e mostra as sugestões num painel.
2. ✅ **API completa:** contas (argon2id), sessões, Postgres com migrations, Claude/OpenAI/Gemini, escolha de provedor e modelo por usuário, chave própria (BYOK) criptografada com AES-GCM, registro de uso e custo, limite de checks por minuto, endpoints de admin.
3. ✅ **Web + app sem conta:** landing com download, admin (uso, instalações, provedores com botão Test). O app não tem login: na primeira execução ele se registra como instalação anônima e guarda tom, provedor, modelo e chave própria no computador.
4. Overlay com sublinhados nos campos e aplicar sugestão com um clique.
5. Instaladores assinados (Windows/macOS), auto-update e monitor do macOS.

## Rodando o backend (API + Postgres + web)

### Com Docker

```bash
cp .env.example .env     # preencha GRAMMISH_ENCRYPTION_KEY (openssl rand -hex 32) e seu email em GRAMMISH_ADMIN_EMAILS
docker compose up --build
```

- Web: http://localhost:3000. O admin fica em `/login`: crie a conta com o email de `GRAMMISH_ADMIN_EMAILS` (só esses emails podem criar conta).
- API: http://localhost:8787.
- Chaves dos provedores: no `.env` (`ANTHROPIC_API_KEY`...) ou na página Admin, que tem prioridade.

### Sem Docker

Requer Go 1.26+, Node 20+, pnpm e um Postgres.

```bash
# API
cd services/api
export DATABASE_URL=postgres://grammish:grammish@localhost:5432/grammish?sslmode=disable
export GRAMMISH_ENCRYPTION_KEY=$(openssl rand -hex 32)   # guarde: sem ela as chaves salvas ficam ilegíveis
export GRAMMISH_ADMIN_EMAILS=voce@exemplo.com
export ANTHROPIC_API_KEY=...                             # ou: ant auth login
go run .                                                 # aplica as migrations e escuta em :8787

# Web (outro terminal)
cd apps/web
cp .env.example .env.local
pnpm dev                                                 # http://localhost:3000
```

### Variáveis da API

| Variável | Padrão | Para quê |
|---|---|---|
| `DATABASE_URL` | `postgres://grammish:grammish@localhost:5432/grammish` | Postgres |
| `GRAMMISH_ENCRYPTION_KEY` | obrigatória | 64 hex (32 bytes), criptografa as chaves de API salvas |
| `GRAMMISH_ADMIN_EMAILS` | vazio | Únicos emails que podem criar conta, todas de admin |
| `GRAMMISH_WEB_URL` | `http://localhost:3000` | URL pública do site |
| `GRAMMISH_DAILY_LIMIT` | `500` | Verificações grátis por instalação por dia com as chaves do serviço (0 = sem limite). Com chave própria não há limite diário |
| `GRAMMISH_TRUST_PROXY` | vazio | `1` atrás de proxy reverso, para limitar novas instalações pelo IP do `X-Forwarded-For` |
| `GRAMMISH_WEB_ORIGINS` | igual a `GRAMMISH_WEB_URL` | Origens liberadas no CORS (separadas por vírgula) |
| `ANTHROPIC_API_KEY` / `OPENAI_API_KEY` / `GEMINI_API_KEY` | vazio | Chave do serviço quando o admin não salvou uma |
| `GRAMMISH_ADDR` | `:8787` | Porta |

## App desktop (no Windows, fora do WSL)

O app precisa rodar nativo para enxergar as outras janelas, então não roda em Docker. Copie o repositório para uma pasta do Windows: compilar a partir de `\\wsl$\...` é lento e costuma falhar.

Pré-requisitos: [Rust](https://rustup.rs) (toolchain MSVC + "Desktop development with C++" do Visual Studio Build Tools), Node 20+ e pnpm.

```powershell
pnpm install
cd apps/desktop
$env:GRAMMISH_API_URL = "http://localhost:8787"   # o WSL2 repassa localhost para o Windows
pnpm tauri dev
```

Não há login: o app já começa a funcionar. Escreva em inglês no Notepad, no Slack ou no Chrome. A engrenagem abre as configurações (tom, provedor, modelo, chave própria). Para um build de produção, defina `GRAMMISH_API_URL` antes do `pnpm tauri build`: o valor fica embutido no app.

## Como funciona

- **Monitor** (`apps/desktop/src-tauri/src/monitor/windows.rs`): a cada 400ms lê o elemento focado via UI Automation. Ignora campos de senha, conteúdo somente leitura e a própria janela do Grammish. Acima de 6000 caracteres, envia só o parágrafo do cursor.
- **Checker** (`checker.rs`): debounce de 900ms, pula texto que não é inglês (detecção local com `whatlang`), cancela a verificação em andamento quando você volta a digitar e chama `POST /v1/check` com tom, provedor e modelo das configurações.
- **Instalação** (`client.rs` + `services/api/installs.go`): na primeira chamada o app faz `POST /v1/installs` e guarda o token em `install.json`; as configurações ficam em `settings.json`, na pasta de configuração do app. Novas instalações são limitadas por IP; cada instalação tem limite por minuto e por dia.
- **Roteamento** (`services/api/providers.go`): provedor e modelo pedidos pelo app, ou o padrão do admin. Se o app manda a chave própria (header `X-Provider-Key`), ela é usada só naquela chamada, sem ser salva nem logada, custo registrado como $0 e sem limite diário; senão a chave do serviço salva no admin; senão a variável de ambiente.
- **Offsets** (`services/api/check.go`): o modelo devolve trecho original e correção. A API localiza cada trecho e calcula as posições em UTF-16, a unidade da UI Automation e do JavaScript.
- **Idiomas:** inglês e português brasileiro. O app detecta o idioma localmente (`en`, `pt-BR`, ou `auto` em textos curtos, quando a IA decide) e não envia outros idiomas. As explicações saem no idioma da interface do app (inglês ou português, igual ao do computador ou escolhido nas configurações).
- **Regras** (`services/api/prompts/check.md` e `rewrite.md`): o que marcar e o que não marcar, regras de cada tom, formato das explicações, e o texto do usuário tratado sempre como dado, nunca como instrução. As tags do texto são escapadas antes do envio. Os mesmos arquivos valem para Claude, OpenAI e Gemini, todos com saída em JSON schema.
- **Tons** (neutral, formal, casual): escolhidos no app e enviados em cada chamada de `/v1/check` e `/v1/rewrite`.
- **Rewrite** (`POST /v1/rewrite`): reescreve o texto inteiro no tom escolhido, mantendo fatos, estrutura e tamanho. No app, botão "Rewrite as …" abaixo do texto.
- **Testar provedor** (admin, botão Test): faz uma verificação real com a chave do serviço e mostra latência e sugestões, ou o erro do provedor (chave recusada, modelo inexistente, limite).

## Testes

```bash
cd services/api
go test ./...                                   # unitários
go test -tags integration ./...                 # API inteira contra um Postgres real (baixado automaticamente, sem Docker)
```

## Limitações conhecidas

- Apps se comportam de formas diferentes na UI Automation. Chrome/Edge expõem melhor os campos com a acessibilidade ativa (`chrome://accessibility`).
- "Copy fix" só copia a correção; aplicar direto no campo vem na fase 4.
- O token do desktop fica num arquivo; mover para o cofre do sistema (Credential Manager/Keychain) é uma melhoria planejada.
- O limite de checks por minuto é em memória: vale para uma instância da API.
- Preços de OpenAI e Gemini começam em 0: preencha no Admin para a estimativa de custo funcionar.
- O monitor do macOS ainda é um stub.

## Licença

Código aberto sob a licença [MIT](LICENSE). Grátis, sem conta: baixe, abra e escreva.
