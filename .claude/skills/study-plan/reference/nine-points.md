# Os 9 pontos da arquitetura de referência

Cada ponto traz o texto da referência (pensada para uma plataforma corporativa de agentes na nuvem), a leitura local já discutida para o Grammish e onde procurar evidência no repositório.

A "leitura local" é o ponto de partida, não a resposta final: confirme no código e em `docs/plano-local.md` antes de escrever, e aponte quando o estado tiver mudado.

Contexto que vale para todos: o Grammish é um app desktop (Tauri, núcleo em Rust) de **um usuário**, que lê o campo de texto em foco em qualquer app e sugere correções em inglês e pt-BR. A decisão é rodar **100% local**: modelo no `llama-server` como sidecar, dados em SQLite, sem a API Go nem Postgres. Ferramentas que são servidores na nuvem viram equivalentes dentro do processo ou num arquivo.

---

## 1. Channels

**Referência:** Web, mobile, Teams, Slack, APIs.

**Leitura local:**
- O canal principal é o próprio app desktop: ele "entra" em qualquer app (Slack, Teams, Chrome, Word, Notepad) pela acessibilidade do sistema (UI Automation no Windows, AX no macOS). Um único canal cobre muitos apps, sem integração por app.
- Canais secundários possíveis: um servidor MCP local (`check` e `rewrite` para Claude Desktop, Cursor e outros), uma CLI para revisar arquivos, uma extensão de navegador onde a acessibilidade falha.
- Cada canal extra precisa passar pelo mesmo gateway (`ai/`), sem caminho paralelo.
- Pontos a analisar: apps em que a acessibilidade falha (Chrome sem acessibilidade ativa, Electron, campos ricos), o painel versus o overlay (fase 7), atalho global e bandeja.

**Onde olhar:** `apps/desktop/src-tauri/src/monitor/`, `apps/desktop/src/App.tsx`, `tauri.conf.json`, a seção "Limitações conhecidas" do `README.md`.

---

## 2. AI Gateway

**Referência:** autenticação, limites de taxa, controle de custo, cache e roteamento de modelos num lugar só. Ferramentas: Azure API Management, LiteLLM, Kong.

**Leitura local:**
- O gateway é um módulo **dentro do processo** (`ai/`), com uma única chamada pública (`check`, `rewrite`, `explain`, `status`). Nada de serviço à parte.
- Autenticação vira: sidecar ouvindo só em `127.0.0.1` com chave aleatória por sessão.
- Limite de taxa vira: fila com um pedido por vez, prioridade ao campo em foco, cancelamento.
- Custo vira: orçamento de tokens (tokenizador real, limite de saída pela entrada, prefixo fixo para cache de prompt, `n_ctx` pequeno). Custo em dinheiro só se a nuvem opcional (BYOK) ficar.
- Cache: por frase, com versão do prompt e hash do modelo na chave.
- Roteamento: `router.rs` com ordem de motores, plano B e circuit breaker; detecção das capacidades de cada motor.
- O gateway antigo (API Go: installs, limites por IP e por dia, custo por chamada) é o que está sendo aposentado.

**Onde olhar:** `apps/desktop/src-tauri/src/ai/` (quando existir), `client.rs`, `checker.rs`, `services/api/providers.go`, `ratelimit.go`, `handlers_check.go`, a seção "Arquitetura alvo" de `docs/plano-local.md`.

---

## 3. Orchestration

**Referência:** um agente supervisor planeja e entrega trabalho a agentes especialistas. Checkpoints para tarefas longas pausarem e retomarem. Ferramentas: LangGraph, Microsoft Agent Framework.

**Leitura local:**
- No caminho principal (checar enquanto a pessoa digita) **não** se usa agente supervisor: várias chamadas ao modelo por frase estouram a latência na CPU, um caminho fixo é mais previsível, e LangGraph e Agent Framework exigiriam distribuir Python ou .NET.
- Os "especialistas" já existem como etapas fixas em código: Hunspell (ortografia), modelo (gramática), prompts separados de rewrite e explicação, router escolhendo o motor.
- Onde a ideia vale: tarefas longas pedidas pela pessoa (revisar o documento inteiro, reescrever em partes, download do modelo, rodadas do eval). Para essas, jobs com etapas gravadas no SQLite (`ai/jobs.rs`), que pausam e retomam.
- Um supervisor que planeja com o modelo só valeria para um recurso aberto do tipo "melhore este documento", e depois de medido no eval.

**Onde olhar:** `checker.rs` (o laço de debounce e cancelamento), `docs/plano-local.md` (fases 3 e 5).

---

## 4. Models

**Referência:** modelo pequeno primeiro, modelo grande quando precisar. Ferramentas: Azure OpenAI, Gemini, Claude, modelos abertos no vLLM.

**Leitura local:**
- Cascata: Hunspell (instantâneo) → modelo local pequeno (check por frase) → modelo local maior ou prompt mais caro só quando precisar (rewrite, clareza, baixa confiança) → nuvem opcional (BYOK), se a decisão a mantiver.
- Perfis por hardware (RAM e VRAM), escolhidos automaticamente; o mínimo é CPU com 8 GB.
- O que define "precisar": confiança por logprobs, tamanho e tipo da tarefa, pedido explícito da pessoa. Calibrar no eval.
- Catálogo de modelos com hash, licença, contexto máximo e capacidades (`models.rs` e `registry.rs`). pt-BR é critério eliminatório.
- vLLM é para servidor com GPU; localmente o runtime é o `llama-server` (llama.cpp), ou Ollama e LM Studio se já estiverem instalados.

**Onde olhar:** `services/api/anthropic.go`, `http_providers.go`, `providers.go` (provedores atuais), `docs/plano-local.md` (fases 2 e 4, decisões em aberto 1 e 2).

---

## 5. Tools

**Referência:** todo sistema que o agente toca passa por MCP. Ações arriscadas esperam aprovação humana.

**Leitura local:**
- Não há agente agindo sozinho. A única ação sobre o mundo é escrever no campo de outro app (fase 7).
- Princípio: **o app nunca aplica nada sozinho**. Toda correção é aplicada por um clique, e antes de aplicar confere se o texto ainda é o mesmo.
- MCP ao contrário: o Grammish pode expor um servidor MCP local com `check` e `rewrite` (ver ponto 1), passando pelo mesmo gateway.
- Ações que mexem em outros apps (SendInput, AX) são as "ferramentas" de risco: escopo mínimo, sem campos de senha, sem a própria janela.

**Onde olhar:** `monitor/windows.rs` (filtros de senha, somente leitura, própria janela), `capabilities/default.json`, `docs/plano-local.md` (fase 7).

---

## 6. Knowledge and memory

**Referência:** RAG, GraphRAG, estado de curto prazo e memória de longo prazo. Ferramentas: Azure AI Search ou Qdrant, Neo4j, Redis, Postgres.

**Leitura local:**
- RAG vetorial e GraphRAG: não por padrão. A correção depende da frase e das vizinhas, não de documentos.
- Curto prazo: estado do campo e do documento em memória (frases, hashes, cache, contexto da frase anterior).
- Longo prazo: SQLite com glossário pessoal, dicionário, sugestões rejeitadas que viram regra, preferências, apps desativados.
- Busca exata (palavras da frase no glossário) em vez de embeddings. Exemplos dinâmicos (few-shot por similaridade) só se o eval mostrar ganho; se entrarem, `sqlite-vec` no mesmo arquivo.
- Consistência no documento (variante do inglês, termos repetidos) como contexto curto, sem RAG.
- Privacidade: o que fica guardado é texto que a pessoa digitou em qualquer app.

**Onde olhar:** `client.rs` (`settings.json`, `install.json`), `services/api/migrations/` (o que o Postgres guardava), `docs/plano-local.md` (fases 3, 4 e 5).

---

## 7. Async backbone

**Referência:** tarefas longas rodam como eventos, não como chamadas HTTP que estouram o tempo. Ferramentas: Kafka, workers no Kubernetes (AKS).

**Leitura local:**
- Uma máquina só: Kafka e Kubernetes não se aplicam.
- Equivalentes: tarefas do tokio, eventos do Tauri para a UI, a fila `ai/queue.rs` com cancelamento, e jobs com etapas gravadas no SQLite (`ai/jobs.rs`) para tarefas longas que pausam e retomam (inclusive depois de fechar o app).
- Prazo e novas tentativas por tipo de chamada (`policy.rs`): check curto e sem nova tentativa; rewrite e explicação mais longos, com uma.
- Supervisão do sidecar como processo filho (reinício, morte junto com o app).

**Onde olhar:** `checker.rs` (`tokio::select!`, `abort`), `lib.rs`, `docs/plano-local.md` (fases 3 e 4).

---

## 8. Trust layer

**Referência:** em volta de tudo. Guardrails em toda entrada e saída. Fallbacks: se um modelo falha, troca de modelo; se um agente falha, passa adiante ou para um humano. Kill switch: parar qualquer agente na hora, sem novo deploy. Evals, tracing e audit log de toda ação. Uma identidade para cada agente. Ferramentas: NeMo Guardrails, Ragas, Langfuse, OpenTelemetry.

**Leitura local:**
- Entrada: `protect.rs` (marcadores para URLs, emails, código, @menções, números, glossário) e texto sempre tratado como dado (`escapeTags`, regras do prompt).
- Saída: saída limitada por gramática e `guard.rs` (tamanho da edição, trechos protegidos, idioma, números e nomes, trecho inexistente, confiança).
- Fallbacks: `router.rs` com plano B e circuit breaker; sem modelo, a ortografia continua e a pessoa decide.
- Kill switch: pausa (já existe, com tempo), desligar por app, atalho global, menu na bandeja, modo "IA desligada, só ortografia".
- Evals: eval próprio de correção gramatical (precisão, recall, F0.5, latência), como trava de regressão. Ragas mede RAG e não serve aqui.
- Tracing: crate `tracing` com um span por etapa; OpenTelemetry só em desenvolvimento. Langfuse é servidor: não por padrão.
- Audit: log de chamadas e de cada correção aplicada (app, tipo, quando).
- Identidade: chave aleatória por sessão no sidecar; cada chamada marcada com motor, modelo e versão do prompt.
- Privacidade dos logs: por padrão só hashes e metadados; texto só em modo debug; retenção com prazo; botão "apagar histórico".

**Onde olhar:** `services/api/prompt.go` (`escapeTags`), `prompts/check.md`, `check.go` (`resolveOffsets`), `checker.rs` (`Paused`), `monitor/windows.rs`, `docs/plano-local.md` (fases 2, 3 e 4).

---

## 9. CI/CD

**Referência:** commit → build → trava de eval → canary 5% → rollout completo. Se a qualidade ou o custo caírem, rollback automático. Prompts e configurações de agente são versionados e publicados como código. Ferramentas: GitHub Actions ou Azure DevOps, Docker, Helm, ArgoCD.

**Leitura local:**
- Não há servidor para canary nem Helm ou ArgoCD. O equivalente de um app desktop:
  - GitHub Actions: build do Windows e do macOS, testes, trava de eval (subconjunto do eval rodando com um modelo pequeno no CI, ou o eval completo antes de cada release);
  - instaladores assinados (e notarizados no macOS), com o `llama-server` baixado de uma release fixada e conferido por checksum;
  - canais do atualizador do Tauri (beta e estável) no lugar do canary: uma porcentagem da base recebe primeiro;
  - rollback: o atualizador aponta de volta para a versão anterior.
- Prompts, schemas, catálogo de modelos e limites de confiança versionados no repositório; a versão do prompt entra na chave do cache e no log.
- Docker só fazia sentido para a API Go, que está sendo aposentada.
- Qualidade em produção sem telemetria: só o que a pessoa optar por exportar.

**Onde olhar:** `.github/workflows/release-desktop.yml`, `apps/desktop/src-tauri/tauri.conf.json`, `docker-compose.yml`, `docs/plano-local.md` (fases 6 e 8).
