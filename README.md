# Grammish

Assistente de escrita em inglês que observa o campo de texto onde você está digitando, em qualquer app, e sugere correções usando LLMs (Claude, OpenAI, Gemini).

## Estrutura

```
apps/desktop/    App Tauri v2: UI em React/TS, núcleo em Rust (monitor de texto)
services/api/    API em Go: /v1/check chama o provedor de LLM e devolve sugestões
apps/web/        (fase 3) Next.js: landing + painel do usuário + admin
```

## Fases

1. **Monitor passivo (atual):** o app lê o campo focado via UI Automation (Windows), espera a digitação parar e mostra as sugestões num painel. A API em Go chama o Claude.
2. API completa: contas, Postgres, escolha de provedor (Claude/OpenAI/Gemini), chave própria opcional, registro de uso.
3. Web: landing com download, painel do usuário, área de admin; login do desktop pelo navegador.
4. Overlay com sublinhados nos campos e aplicar sugestão com um clique.
5. Instaladores assinados (Windows/macOS) e auto-update. Implementação do monitor no macOS.

## Rodando a fase 1

### 1. API (WSL ou qualquer Linux/macOS)

Requer Go 1.25+ (neste WSL está em `~/.local/go/bin`).

```bash
cd services/api
ant auth login                      # ou: export ANTHROPIC_API_KEY=...
export GRAMMISH_DEV_TOKEN=$(openssl rand -hex 24)
echo $GRAMMISH_DEV_TOKEN            # copie: o app desktop usa o mesmo valor
go run .                            # escuta em :8787
```

Variáveis opcionais: `GRAMMISH_ADDR` (padrão `:8787`), `GRAMMISH_ANTHROPIC_MODEL` (padrão `claude-opus-5-5`; use `claude-haiku-5-5` para menor latência e custo).

Teste rápido:

```bash
curl -s localhost:8787/v1/check -H "Authorization: Bearer $GRAMMISH_DEV_TOKEN" \
  -d '{"text":"I has a apple and she dont like it."}'
```

### 2. App desktop (no Windows, fora do WSL)

O app precisa rodar nativo no Windows para enxergar as outras janelas. Compilar a partir de `\\wsl$\...` é lento e costuma falhar: copie o repositório para uma pasta do Windows (ou use git).

Pré-requisitos no Windows: [Rust](https://rustup.rs) (toolchain MSVC + "Desktop development with C++" do Visual Studio Build Tools), Node 20+ e pnpm. O WebView2 já vem no Windows 11.

```powershell
cd grammish
pnpm install
cd apps/desktop
$env:GRAMMISH_DEV_TOKEN = "<o mesmo token da API>"
$env:GRAMMISH_API_URL = "http://localhost:8787"   # o WSL2 repassa localhost para o Windows
pnpm tauri dev
```

Abra o Notepad, o Slack ou um campo de texto no Chrome e escreva em inglês. O painel do Grammish (sempre no topo) mostra as sugestões cerca de 1s depois que você para de digitar.

## Como o monitor funciona

- `apps/desktop/src-tauri/src/monitor/windows.rs`: a cada 400ms lê o elemento focado via UI Automation. Ignora campos de senha, conteúdo somente leitura e a própria janela do Grammish. Se o texto passar de 6000 caracteres, envia só o parágrafo onde está o cursor.
- `apps/desktop/src-tauri/src/checker.rs`: debounce de 900ms, cancela a verificação em andamento quando você volta a digitar, chama `POST /v1/check` e emite os eventos `status` e `suggestions` para a UI.
- `services/api/check.go`: o modelo devolve o trecho original e a correção, sem posições. A API localiza cada trecho no texto e calcula os offsets em UTF-16 (a unidade usada pela UI Automation e pelo JavaScript), que a fase 4 usa para sublinhar e aplicar as correções.

## Limitações conhecidas (fase 1)

- Apps se comportam de formas diferentes na UI Automation. Chrome/Edge expõem melhor os campos quando a acessibilidade está ativa (abrir `chrome://accessibility` ajuda nos testes).
- O botão "Copy fix" só copia a correção. Aplicar direto no campo vem na fase 4.
- O monitor do macOS ainda é um stub.
