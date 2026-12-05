# Arquitetura do Grammish

> Gerado por /study-plan em 2026-12-05, a partir do commit `1cb5acb` (com mudanças não commitadas em 17 arquivos). Fontes: `docs/plano-local.md`, código.

## Visão geral

O Grammish lê o campo de texto em foco em qualquer app, pela acessibilidade do sistema, e sugere correções em inglês e pt-BR enquanto a pessoa digita. Hoje cada check passa por uma API Go com Postgres, que chama Claude, OpenAI ou Gemini na nuvem. A decisão é rodar **100% local**: um modelo aberto no `llama-server` (llama.cpp) como sidecar do app, os dados em SQLite e nenhum servidor. A robustez da IA não vem de modelo maior. Ela vem de um gateway dentro do processo que controla o que entra no modelo (orçamento de tokens, trechos protegidos), valida o que sai (saída limitada por gramática, guardas, confiança) e aguenta falhas do motor (plano B, circuit breaker, ortografia como piso). Tudo isso é medido num eval próprio.

## Restrições que moldam tudo

- **Um usuário, uma máquina:** não há multiusuário, contas, cobrança nem frota de servidores.
- **Sem servidor:** tudo roda dentro do app ou como processo filho dele. Nada que exija instalar ou manter um serviço.
- **CPU como mínimo:** 8 GB de RAM, sem GPU dedicada. O hardware é detectado e o perfil de modelo, escolhido.
- **Windows e macOS:** o Windows já tem monitor (UIA); o macOS é trabalho novo (AX). Linux fica fora.
- **Privacidade:** o app vê o que a pessoa digita em qualquer programa. Nada sai da máquina, e o que fica guardado localmente também é minimizado.
- **Latência por frase:** a sugestão precisa chegar enquanto a pessoa ainda está no contexto. A meta exata é decidida na fase 2 do plano.

## Diagrama geral

```
                 ┌──────────────── Tauri app (um processo) ────────────────┐
 app qualquer    │                                                          │
 (Slack, Word,   │  monitor/ (UIA, AX) ──► checker.rs ──► spell.rs (Hunspell)│
  Chrome...)  ◄──┼── apply (fase 7)          │                               │
                 │                           ▼                               │
                 │            ai/gateway.rs  (check, rewrite, explain, jobs)  │
                 │   cache → protect → context → queue → router → policy     │
                 │                                  │                        │
                 │                ┌─────────────────┼──────────────┐         │
                 │                ▼                 ▼              ▼         │
                 │        engines/sidecar   engines/openai    engines/remote │
                 │        (llama-server)    (Ollama, LM Studio) (opcional)   │
                 │                │                                          │
                 │                └─► diff → guard → filtro pessoal → log    │
                 │                                                          │
                 │  store.rs (SQLite): config, cache, glossário, rejeitados, │
                 │                     jobs, log de chamadas, audit          │
                 │  UI (React): painel, bandeja, atalho, debug, overlay      │
                 └──────────────────────────────────────────────────────────┘
                   llama-server: processo filho, 127.0.0.1, chave por sessão
```

Caminho de uma frase: o monitor percebe a mudança → `checker.rs` segmenta e acha as frases alteradas → Hunspell marca na hora → `gateway.check` consulta o cache → protege trechos → monta o prompt no orçamento → fila → router escolhe o motor saudável → modelo com saída limitada → diff → guardas → filtro pessoal → cache e log → UI.

## Os 9 pontos em resumo

| # | Ponto | Referência (nuvem) | No Grammish | Veredito | Estado | Fase |
|---|---|---|---|---|---|---|
| 1 | Channels | Web, mobile, Teams, Slack, APIs | Acessibilidade do SO cobre qualquer app; MCP e CLI opcionais pelo mesmo gateway | **adapta** | Windows funciona, macOS é stub | 3, 7, 8, nova |
| 2 | AI Gateway | APIM, LiteLLM, Kong | Módulo `ai/` no processo: fila, orçamento de tokens, cache, router | **adapta** | Gateway antigo na API Go; `ai/` planejado | 1, 3, 4 |
| 3 | Orchestration | LangGraph, Agent Framework | Caminho fixo no check; jobs com checkpoint no SQLite para tarefas longas | **adapta** | Laço de debounce e cancelamento existe | 3, 5, nova |
| 4 | Models | Azure OpenAI, Gemini, Claude, vLLM | Cascata Hunspell → modelo pequeno → modelo maior → nuvem opcional; perfis por hardware | **adota** (a ideia) | Só provedores de nuvem | 2, 4, nova |
| 5 | Tools | MCP, aprovação humana | Nada é aplicado sem clique; MCP exposto, não consumido | **adapta** | "Copy fix" para a área de transferência | 7, nova |
| 6 | Knowledge and memory | Qdrant, Neo4j, Redis, Postgres | Estado em memória + SQLite; busca exata no glossário; sem RAG vetorial | **adapta** | `settings.json` e `install.json`; Postgres no servidor | 3, 4, 5 |
| 7 | Async backbone | Kafka, AKS | tokio, eventos do Tauri, fila, jobs no SQLite, supervisão do sidecar | **adapta** | tokio e eventos existem | 3, 4, nova |
| 8 | Trust layer | NeMo, Ragas, Langfuse, OTel | protect, guard, router, kill switch, eval, `tracing`, audit com privacidade | **adota** (sem as ferramentas) | Prompt trata texto como dado; pausa existe | 2, 3, 4, nova |
| 9 | CI/CD | Actions, Docker, Helm, ArgoCD | Actions + trava de eval + assinatura + atualizador com rollout gradual e rollback | **adapta** | Release só do Windows, sem eval nem updater | 6, 8, nova |

---

## 1. Channels

### O que a referência propõe
Atender a pessoa onde ela está: web, mobile, Teams, Slack e APIs.

### Leitura para o Grammish
**adapta.** Aqui o canal não é uma integração por app: a acessibilidade do sistema dá acesso ao campo em foco em qualquer programa (Slack, Teams, Chrome, Word) com um único monitor. Canais extras só valem se reaproveitarem o mesmo gateway, sem outro caminho para o modelo. Mobile e web não se aplicam a um app desktop local.

### Estado atual
- Existe: o monitor do Windows via UI Automation (`apps/desktop/src-tauri/src/monitor/windows.rs:33`), com polling a cada 400 ms (`apps/desktop/src-tauri/src/checker.rs:13`) e leitura do documento inteiro (`monitor/windows.rs:56`). Acima de 6000 caracteres, lê só o parágrafo do cursor (`monitor/mod.rs:12`, `monitor/windows.rs:83`).
- Existe: um painel fixo sempre no topo (`apps/desktop/src-tauri/tauri.conf.json`, `"alwaysOnTop": true`) que recebe os eventos `status`, `suggestions` e `pause` (`apps/desktop/src/App.tsx:201`).
- Existe como stub: o monitor do macOS sempre devolve nada (`monitor/macos.rs:20`).
- Limitação conhecida: Chrome e Edge só expõem bem os campos com a acessibilidade ativa (`README.md:105`).
- Planejado: monitor orientado a eventos (fase 3), overlay com sublinhados (fase 7), monitor AX (fase 8).

### Desenho proposto
- **Canal principal:** o monitor por SO atrás do trait `TextMonitor` (`monitor/mod.rs`), passando a reagir a eventos (FocusChanged e TextChanged) em vez de ler o campo a cada 400 ms.
- **Superfícies na UI:** painel (hoje), bandeja e atalho global (ver ponto 8), overlay de sublinhados (fase 7).
- **Canais secundários**, todos como clientes do gateway do app em execução, nunca com um modelo próprio (dois processos com o modelo dobrariam a memória):
  - `grammish-mcp`: um binário pequeno que expõe `check` e `rewrite` via MCP (stdio) para Claude Desktop, Cursor e outros, e fala com o app por IPC local (named pipe no Windows, socket Unix no macOS) com um token gravado na pasta do app;
  - `grammish` CLI: revisar um arquivo (`grammish check README.md`), pelo mesmo IPC.
- **Diagnóstico de canal:** a UI mostra quando o app em foco não expõe texto ("este app não é compatível"), em vez de ficar calada.

### Ferramentas locais
| Referência | Equivalente local | Por quê |
|---|---|---|
| Integração Teams/Slack | Acessibilidade do SO (UIA, AX) | Um monitor cobre todos os apps, sem token nem integração por fornecedor |
| Web / mobile | Não se aplica | App desktop local; a landing continua só como página de download |
| APIs | IPC local + `grammish-mcp` e CLI | Outros programas da mesma máquina usam o mesmo gateway |

### Lacunas e tarefas
- [ ] Monitor do Windows orientado a eventos, com o polling só como fallback (fase 3).
- [ ] Estado "app não compatível" quando o campo em foco não expõe texto (nova, entra na fase 3).
- [ ] IPC local autenticado do gateway (named pipe / socket Unix + token) (nova, fase 5).
- [ ] Binário `grammish-mcp` com `check` e `rewrite` (nova, fase 5, depende da decisão em aberto).
- [ ] CLI `grammish check <arquivo>` (nova, fase 5, opcional).
- [ ] Overlay com sublinhados (fase 7) e monitor AX (fase 8).

### Como medir
- Uma lista fixa de apps (Notepad, Word, Chrome, Edge, Slack, Teams) com o resultado "lê / não lê" registrado a cada release.
- Com o monitor por eventos, o uso de CPU do app parado fica perto de zero (comparar com o polling atual no Gerenciador de Tarefas).
- `grammish-mcp` responde a `check` com o app aberto e devolve erro claro com o app fechado.

### Riscos e decisões em aberto
- Apps Electron e editores ricos expõem pouco texto pela acessibilidade. Uma extensão de navegador resolveria parte, mas é mais um canal para manter.
- Vale ter MCP e CLI na primeira versão local, ou só depois da fase 7?

---

## 2. AI Gateway

### O que a referência propõe
Autenticação, limites de taxa, controle de custo, cache e roteamento de modelos num lugar só. Ferramentas: Azure API Management, LiteLLM, Kong.

### Leitura para o Grammish
**adapta.** As funções valem; o serviço não. O gateway é um módulo dentro do processo (`ai/`), com uma única chamada pública, como decidido no plano. Autenticação vira isolamento local, limite de taxa vira fila de um pedido por vez, e custo vira orçamento de tokens (latência e memória, não dinheiro).

### Estado atual
- Existe, a ser aposentado: o gateway na API Go.
  - Roteamento de provedor e modelo: `services/api/providers.go:67`.
  - Custo por chamada: `services/api/providers.go:109`, gravado em `usage_events` (`services/api/handlers_check.go:125`).
  - Limite por minuto em memória: `services/api/ratelimit.go:24`; limite diário: `services/api/handlers_check.go:92`; novas instalações por IP: `services/api/main.go:35`.
  - Prazo de 45 s e até 4096 tokens de saída por check: `services/api/handlers_check.go:264`, `:269`.
  - Chave própria por header: `services/api/handlers_check.go:35`.
- Existe no app: um cliente HTTP com prazo de 60 s (`apps/desktop/src-tauri/src/client.rs:85`) e erros pensados para a nuvem (`client.rs:52`).
- Planejado: `ai/` com gateway, registry, router, policy, error, queue, context, cache, log (fases 1, 3 e 4). A pasta ainda não existe.

### Desenho proposto
A interface e a estrutura de `ai/` estão em `docs/plano-local.md` ("Arquitetura alvo"). Aqui ficam só as responsabilidades:

| Função da referência | Módulo | Comportamento |
|---|---|---|
| Autenticação | `engines/sidecar.rs` | Sidecar só em `127.0.0.1`, porta aleatória, `--api-key` aleatória por sessão; o IPC dos canais secundários usa token próprio |
| Limite de taxa | `queue.rs` | Um pedido por vez, prioridade ao campo em foco, a edição nova cancela a anterior |
| Custo | `context.rs` | Orçamento de tokens por chamada, saída máxima pela entrada, prefixo fixo para o cache de prompt |
| Cache | `cache.rs` | Por frase; chave com hash da frase, versão do prompt, hash do modelo, tom e idioma |
| Roteamento | `router.rs` + `registry.rs` | Ordem dos motores, capacidades detectadas, circuit breaker (ver ponto 8) |
| Prazos | `policy.rs` | Check curto e sem nova tentativa; rewrite e explain mais longos, com uma |
| Erros | `error.rs` | `AiError` único para a UI, no lugar de `ApiError` |
| Uso | `log.rs` | Tokens, latência, motor, acerto de cache (ver ponto 8 para privacidade) |

Os estados de nuvem saem da UI: `rate_limited`, `daily_limit` e `provider_error` (`apps/desktop/src/App.tsx:32`) dão lugar aos de `AiError` e `gateway.status()`.

### Ferramentas locais
| Referência | Equivalente local | Por quê |
|---|---|---|
| Azure API Management, Kong | Módulo `ai/` no processo | Um usuário e um processo: um serviço à parte seria mais uma peça para iniciar e vigiar |
| LiteLLM | trait `Engine` + `engines/openai.rs` | llama-server, Ollama e LM Studio falam o formato da OpenAI; um cliente cobre os três |
| Limite por IP/dia | Fila de um pedido | O recurso escasso é a CPU/GPU local, não uma cota |

### Lacunas e tarefas
- [ ] `ai/gateway.rs` com a interface final e o motor `legacy` (fase 1).
- [ ] `context.rs`, `cache.rs`, `queue.rs`, `policy.rs` (fase 3).
- [ ] `registry.rs`, `router.rs`, detecção de capacidades (fase 4).
- [ ] Remover `ApiError::RateLimited`, `DailyLimit` e os estados correspondentes do `App.tsx` (fase 4).
- [ ] `gateway.status()` exposto como evento para a UI e para o painel de debug (fase 4).

### Como medir
- Teste: dez edições seguidas no mesmo campo geram no máximo um check em andamento e nenhum resultado obsoleto na UI.
- Teste: trocar a versão do prompt invalida o cache (cache miss na mesma frase).
- Log: a soma de tokens de entrada por check de uma frase fica dentro do orçamento definido em `context.rs`.

### Riscos e decisões em aberto
- Sem a nuvem opcional, o "custo" deixa de existir; com ela (BYOK), o gateway volta a precisar de contagem de custo por motor. Depende da decisão sobre BYOK.

---

## 3. Orchestration

### O que a referência propõe
Um agente supervisor planeja e passa trabalho a agentes especialistas, com checkpoints para tarefas longas pausarem e retomarem. Ferramentas: LangGraph, Microsoft Agent Framework.

### Leitura para o Grammish
**adapta.** No check enquanto a pessoa digita, um supervisor faria várias chamadas ao modelo por frase. Na CPU isso estoura a latência, deixa o resultado menos previsível e exigiria distribuir Python ou .NET junto do app. Os "especialistas" já existem como etapas fixas em código. O que vale da referência são os **checkpoints** para tarefas longas pedidas pela pessoa.

### Estado atual
- Existe: o laço de orquestração do check, com debounce de 900 ms (`apps/desktop/src-tauri/src/checker.rs:14`), `tokio::select!` (`checker.rs:170`), cancelamento do check em andamento quando a pessoa volta a digitar (`checker.rs:175`) e um mínimo de 3 palavras (`checker.rs:15`).
- Existe: o rewrite como chamada única e síncrona (`apps/desktop/src-tauri/src/client.rs:240`).
- Não existe: tarefa longa com estado salvo.

### Desenho proposto
- **Check:** caminho fixo do gateway (ver o diagrama geral). Os especialistas são etapas: `spell.rs` (ortografia), prompt de check (gramática), `explain` (explicação sob demanda), prompt de rewrite (tom).
- **Jobs** (`ai/jobs.rs`) para tarefas longas: revisar o documento inteiro, reescrever um texto grande em partes, baixar o modelo, rodar o eval.

```rust
pub struct Job { id: i64, kind: JobKind, state: JobState, step: u32, total: u32, payload: Json }
pub enum JobState { Queued, Running, Paused, Done, Failed(String), Cancelled }

impl Gateway {
    pub async fn submit(&self, kind: JobKind, payload: Json) -> i64;  // grava no SQLite
    pub fn pause(&self, id: i64); pub fn resume(&self, id: i64); pub fn cancel(&self, id: i64);
}
```

- Cada etapa grava o resultado parcial no SQLite antes de seguir. Ao reabrir o app, os jobs em `Running` voltam a `Paused` e a pessoa decide retomar.
- Jobs rodam com prioridade menor que o check na mesma fila (ver ponto 7).

### Ferramentas locais
| Referência | Equivalente local | Por quê |
|---|---|---|
| LangGraph / Agent Framework | Etapas fixas em Rust + `ai/jobs.rs` | Sem runtime extra; caminho previsível; latência controlada |
| Checkpoints | Tabela `jobs` no SQLite | Sobrevive a fechar o app, sem servidor |
| Supervisor que planeja | Nenhum por enquanto | Só valeria num recurso aberto ("melhore este documento"), medido no eval |

### Lacunas e tarefas
- [ ] `ai/jobs.rs` com a tabela `jobs` no SQLite, pausar, retomar e cancelar (nova, fase 5).
- [ ] O download do modelo da fase 4 vira o primeiro job, retomável (fase 4).
- [ ] Recurso "revisar o documento inteiro" como job por partes (nova, depois da fase 5).

### Como medir
- Teste: matar o app no meio de um job e reabrir mostra o job pausado na etapa certa, e retomar não refaz etapas concluídas.
- Teste: com um job rodando, um check do campo em foco passa na frente.

### Riscos e decisões em aberto
- Orquestração com agentes (supervisor + especialistas via modelo): vale ter algum recurso que precise disso, ou ficam só os jobs?

---

## 4. Models

### O que a referência propõe
Começar pelo modelo pequeno e ir para o grande quando precisar. Ferramentas: Azure OpenAI, Gemini, Claude, modelos abertos no vLLM.

### Leitura para o Grammish
**adota** a ideia, com outros modelos. A cascata é natural aqui: o mais barato resolve a maior parte (ortografia), o modelo local pequeno faz o check por frase, e só o que pede mais vai para um modelo maior. vLLM é para servidor com GPU; localmente o runtime é o `llama-server`.

### Estado atual
- Existe: três provedores de nuvem, `anthropic`, `openai` e `gemini` (`services/api/providers.go:13`), com saída em JSON schema (`services/api/anthropic.go:25`, `services/api/http_providers.go`).
- Existe: a detecção local de idioma, que já evita mandar outros idiomas (`apps/desktop/src-tauri/src/checker.rs:226`).
- Não existe: modelo local, catálogo, perfil por hardware.
- Planejado: eval para escolher o modelo (fase 2), `models.rs` e `registry.rs` (fase 4).

### Desenho proposto
Cascata, decidida pelo `router.rs`:

| Nível | O que roda | Quando |
|---|---|---|
| 0 | Hunspell (`spell.rs`) | Sempre, instantâneo |
| 1 | Modelo local pequeno do perfil | Check de cada frase alterada |
| 2 | Modelo local maior, ou o mesmo com prompt mais longo | Rewrite, clareza, frase em que o nível 1 ficou abaixo do limite de confiança, ou pedido explícito |
| 3 | Nuvem (BYOK) | Só se a decisão em aberto mantiver, e só com a pessoa pedindo |

- **Perfis por hardware** em `models.rs`: o catálogo tem RAM mínima, VRAM e contexto máximo; o app escolhe o perfil e a pessoa pode trocar.
- **Escalar exige motivo medido:** os limites de confiança vêm do eval (fase 2). Sem logprobs no motor, o nível 2 só roda por pedido explícito.
- **Um nível 2 local** só se couber na memória junto do nível 1. Senão o nível 2 é o mesmo modelo com mais orçamento de tokens, para não recarregar modelos.
- O `registry.rs` permite um modelo por idioma, se o eval mostrar que nenhum vai bem em en e pt-BR ao mesmo tempo.

### Ferramentas locais
| Referência | Equivalente local | Por quê |
|---|---|---|
| vLLM | `llama-server` (llama.cpp) como sidecar | Roda em CPU, GPU e Metal; GGUF quantizado; um binário |
| Azure OpenAI, Gemini, Claude | `engines/remote.rs` opcional | Só se BYOK ficar |
| Model routing | `router.rs` + limites do eval | A decisão de escalar precisa ser medida, não adivinhada |

### Lacunas e tarefas
- [ ] Eval com modelos candidatos no perfil mínimo de CPU, pt-BR eliminatório (fase 2).
- [ ] Catálogo em `models.rs` com perfis, hash e licença (fase 4).
- [ ] Regra de escalada do nível 1 para o 2, com o limite de confiança calibrado (nova, fases 2 e 4).
- [ ] Medir no eval se o nível 2 melhora a precisão o bastante para pagar a latência (nova, fase 2).

### Como medir
- Eval: precisão e F0.5 do nível 1 sozinho versus nível 1 + escalada, com a latência p95 de cada um.
- Log: porcentagem de frases que escalam para o nível 2 (se passar de uma fração pequena, o nível 1 está fraco ou o limite está errado).

### Riscos e decisões em aberto
- Família de modelo e quantização por perfil (decisão do plano, com os números da fase 2).
- Dois modelos carregados ao mesmo tempo não cabem no perfil mínimo: o nível 2 nesse perfil talvez não exista.

---

## 5. Tools

### O que a referência propõe
Todo sistema que o agente toca passa por MCP, e ações arriscadas esperam aprovação humana.

### Leitura para o Grammish
**adapta.** Não há agente agindo sozinho. A única ação sobre o mundo é escrever no campo de outro app, e ela já nasce com aprovação humana: nada é aplicado sem um clique. MCP entra ao contrário: o Grammish **expõe** ferramentas (ver ponto 1), não consome.

### Estado atual
- Existe: "Copy fix" copia a correção para a área de transferência (`apps/desktop/src/App.tsx:223`, `:327`); aplicar direto no campo ainda não existe (`README.md:106`).
- Existe: o monitor ignora campos de senha e a própria janela (`apps/desktop/src-tauri/src/monitor/windows.rs:35`) e conteúdo somente leitura (`monitor/windows.rs:47`).
- Existe: as permissões do app são só `core:default` (`apps/desktop/src-tauri/capabilities/default.json`).
- Planejado: aplicar a correção, conferindo antes se o texto ainda é o mesmo (fase 7).

### Desenho proposto
- **Princípio: o app nunca aplica nada sozinho.** Toda escrita em outro app vem de um clique ou atalho da pessoa, sobre uma sugestão visível.
- **Aplicar com verificação** (fase 7): reler o campo, conferir que `[start, end)` ainda é igual a `original`, e só então selecionar e digitar a correção. Divergiu: recalcular ou descartar, sem escrever.
- **Escopo mínimo das ações de risco:** a escrita só acontece no campo que estava em foco quando a sugestão foi gerada, nunca em campo de senha nem na própria janela.
- **MCP exposto:** `grammish-mcp` oferece `check` e `rewrite`, que só **leem** texto e devolvem sugestões. Não há ferramenta MCP que escreva em outro app.

### Ferramentas locais
| Referência | Equivalente local | Por quê |
|---|---|---|
| MCP para tudo o que o agente toca | Não se aplica (sem agente) | As "ferramentas" são a acessibilidade do SO, usada pelo próprio app |
| MCP como servidor | `grammish-mcp` (opcional) | Outros assistentes da máquina usam as regras e o modelo do Grammish |
| Aprovação humana | Clique por sugestão | Já é o modelo do produto |

### Lacunas e tarefas
- [ ] Escrever o princípio "nunca aplica sozinho" no plano e nos testes da fase 7 (nova, fase 7).
- [ ] Verificação do texto antes de aplicar (fase 7).
- [ ] Ferramentas MCP somente de leitura, se o MCP entrar (nova, fase 5).

### Como medir
- Teste: editar o campo entre o check e o clique faz o aplicar desistir, sem escrever nada.
- Teste: nenhuma sugestão é aplicada sem um evento de clique ou atalho no log de audit (ver ponto 8).

### Riscos e decisões em aberto
- `SendInput` digita no app que estiver em foco no momento: se o foco mudar entre o clique e a digitação, o texto vai para o lugar errado. A fase 7 precisa reconfirmar o foco imediatamente antes de digitar.

---

## 6. Knowledge and memory

### O que a referência propõe
RAG, GraphRAG, estado de curto prazo e memória de longo prazo. Ferramentas: Azure AI Search ou Qdrant, Neo4j, Redis, Postgres.

### Leitura para o Grammish
**adapta.** A correção depende da frase e das vizinhas, não de buscar documentos: RAG vetorial e GraphRAG não entram por padrão. Memória vale, mas pequena e local: o estado do campo em memória e as preferências da pessoa num arquivo SQLite.

### Estado atual
- Existe: configurações em `settings.json` (`apps/desktop/src-tauri/src/client.rs:83`) e token de instalação em `install.json` (`client.rs:82`), inclusive a chave própria em texto puro (`client.rs:35`). O README já marca o cofre do sistema como melhoria (`README.md:107`).
- Existe: memória de curto prazo mínima, o último snapshot checado (`apps/desktop/src-tauri/src/checker.rs:181`).
- Existe no servidor, a aposentar: 9 tabelas no Postgres (`services/api/migrations/`), nenhuma útil num app local (ver o plano).
- Planejado: cache por frase (fase 3), SQLite (fase 4), glossário e feedback (fase 5).

### Desenho proposto
| Memória | Onde | Conteúdo |
|---|---|---|
| Curto prazo (por campo) | Memória do `checker` | Frases e hashes do campo, sugestões vivas, a frase anterior como contexto |
| Curto prazo (por documento) | Memória | Variante do inglês, termos repetidos (consistência) |
| Longo prazo | SQLite (`store.rs`) | Configurações, dicionário, glossário, regras de rejeição, apps desativados, cache com TTL, jobs, log |
| Segredos | Keychain do SO | Chave da nuvem, só se BYOK ficar |

- **Recuperação por busca exata:** as palavras da frase consultam o glossário; só os termos que aparecem entram no prompt.
- **Embeddings só com prova:** exemplos dinâmicos por similaridade são um experimento da fase 5. Se entrarem, os vetores ficam no mesmo arquivo SQLite (extensão `sqlite-vec`), sem banco vetorial à parte.
- **Privacidade do que fica guardado** (ver ponto 8): o cache guarda hash da frase e as sugestões; o texto completo só no modo debug.

### Ferramentas locais
| Referência | Equivalente local | Por quê |
|---|---|---|
| Postgres | SQLite (`rusqlite`, WAL) | Arquivo dentro do app, sem servidor, sem `pg_upgrade` |
| Redis | Memória do processo | Um processo só; não há estado para compartilhar |
| Qdrant / Azure AI Search | Nenhum; `sqlite-vec` se o experimento provar ganho | A correção não depende de documentos |
| Neo4j / GraphRAG | Nenhum | Não há grafo de conhecimento a consultar |

### Lacunas e tarefas
- [ ] Cache por frase em memória (fase 3) e no SQLite (fase 4).
- [ ] `store.rs` com migração do `settings.json` (fase 4).
- [ ] Glossário, regras de rejeição, consistência no documento (fase 5).
- [ ] Remover `install.json` (fase 4) e, se BYOK ficar, a chave para o keychain (decisão em aberto).
- [ ] TTL e limite de tamanho do cache e do log, com limpeza automática (nova, fase 4).

### Como medir
- Teste: as palavras do glossário nunca recebem sugestão.
- Teste: reabrir o app mantém configurações, dicionário e regras, e o cache de uma frase já vista evita a chamada ao modelo.
- O arquivo SQLite fica abaixo de um teto definido depois de semanas de uso simulado.

### Riscos e decisões em aberto
- Quanto tempo guardar cache e log? A resposta afeta privacidade e desempenho.

---

## 7. Async backbone

### O que a referência propõe
Tarefas longas rodam como eventos, não como chamadas HTTP que estouram o tempo. Ferramentas: Kafka, workers no Kubernetes (AKS).

### Leitura para o Grammish
**adapta.** Numa máquina só não há fila distribuída nem cluster. O princípio vale igual: nada de longo preso numa chamada com prazo, e o trabalho pesado corre fora do fio da UI. Os equivalentes são tarefas do tokio, eventos do Tauri, a fila do gateway e os jobs no SQLite.

### Estado atual
- Existe: o monitor numa thread própria, porque objetos UIA ficam presos à thread (`apps/desktop/src-tauri/src/checker.rs:144`), mandando snapshots por canal para o laço assíncrono (`checker.rs:170`).
- Existe: resultados e estado vão para a UI como eventos (`checker.rs:168`, `apps/desktop/src/App.tsx:201`).
- Existe: o rewrite é uma chamada que espera a resposta, com o prazo de 60 s do cliente (`apps/desktop/src-tauri/src/client.rs:85`, `:240`).
- Não existe: fila com prioridade, jobs persistentes, supervisão de processo filho.

### Desenho proposto
- **Fila única do motor** (`ai/queue.rs`) com três prioridades: check do campo em foco > rewrite e explain pedidos pela pessoa > etapas de jobs. Um pedido por vez no motor, com `CancellationToken` chegando até a chamada HTTP do sidecar.
- **Rewrite como evento:** `rewrite` devolve um id na hora; o progresso e o resultado chegam por evento, e a UI pode cancelar. Textos longos viram job (ver ponto 3).
- **Jobs** no SQLite, executados pela mesma fila na prioridade mais baixa.
- **Supervisão do sidecar** (fase 4): o processo filho é vigiado por uma tarefa que reinicia com backoff, e morre junto com o app (Job Object no Windows, vigia do processo pai no macOS).

### Ferramentas locais
| Referência | Equivalente local | Por quê |
|---|---|---|
| Kafka | Canais do tokio + eventos do Tauri | Produtor e consumidor no mesmo processo |
| Workers no AKS | Tarefas do tokio + o sidecar | Um motor, uma máquina |
| Persistência de eventos | Tabela `jobs` no SQLite | Retomar depois de fechar o app |

### Lacunas e tarefas
- [ ] `ai/queue.rs` com prioridade e cancelamento até o motor (fase 3).
- [ ] `rewrite` assíncrono por evento, com cancelamento na UI (nova, fase 3).
- [ ] Jobs executados pela fila na prioridade mais baixa (nova, fase 5).
- [ ] Supervisão e morte do sidecar junto com o app (fase 4).

### Como medir
- Teste: durante um rewrite longo, um check do campo em foco começa sem esperar o rewrite terminar a fila (o rewrite é pausado ou o check entra no próximo slot, conforme a política).
- Teste: matar o app à força não deixa `llama-server` rodando (Gerenciador de Tarefas / `ps`).

### Riscos e decisões em aberto
- Com `--parallel 1` no sidecar, um rewrite longo ocupa o motor. Preempção do rewrite em favor do check, ou dois slots no sidecar quando houver memória?

---

## 8. Trust layer

### O que a referência propõe
Em volta de tudo: guardrails em toda entrada e saída; fallbacks (trocar de modelo, passar para um humano); kill switch sem novo deploy; evals, tracing e audit de toda ação; identidade para cada agente. Ferramentas: NeMo Guardrails, Ragas, Langfuse, OpenTelemetry.

### Leitura para o Grammish
**adota** todas as funções, sem as ferramentas: NeMo é Python, Ragas mede RAG e Langfuse é servidor. Para um app que vê tudo o que a pessoa digita, esta é a camada mais importante, e inclui um item que a referência não cita: a privacidade dos próprios logs.

### Estado atual
- Existe: as regras tratam o texto como dado, nunca como instrução (`services/api/prompts/check.md:13`), e as tags são escapadas (`services/api/prompt.go:70`), com teste (`services/api/check_test.go:37`).
- Existe: a saída em JSON schema (`services/api/prompt.go:76`) e o descarte de sugestões cujo trecho não está no texto (`services/api/check.go:47`), com testes (`check_test.go:8`, `:28`).
- Existe: outros idiomas não saem da máquina (`apps/desktop/src-tauri/src/checker.rs:226`).
- Existe: pausa indefinida ou por tempo (`checker.rs:19`, `:53`), acionada pela UI (`apps/desktop/src/App.tsx:210`).
- Existe: filtro de senha, somente leitura e própria janela (`monitor/windows.rs:35`, `:47`).
- Não existe: eval, tracing, audit, atalho global, bandeja, fallback de motor.
- Planejado: `protect.rs`, `guard.rs`, logprobs, eval como trava (fases 2 e 3), router com plano B (fase 4).

### Desenho proposto
| Função | Onde | Como |
|---|---|---|
| Guardrail de entrada | `ai/protect.rs` + prompt | Marcadores para URLs, emails, código, @menções, números e glossário; texto sempre como dado; tags escapadas |
| Guardrail de saída | saída limitada + `ai/guard.rs` | Rejeita edição grande demais, trecho protegido tocado, idioma, números ou nomes mudados, trecho inexistente, confiança baixa |
| Fallback de modelo | `ai/router.rs` | Plano B entre motores e circuit breaker |
| "Passar para um humano" | `checker.rs` + UI | Sem motor, a ortografia continua e a UI diz que o modelo está indisponível; a pessoa decide |
| Kill switch | UI + `checker.rs` | Pausa (existe), **atalho global**, **menu na bandeja**, desligar por app, modo "só ortografia" que não carrega o modelo |
| Evals | `eval/` | Eval próprio de correção (ver ponto 9 para a trava) |
| Tracing | crate `tracing` | Um span por etapa do gateway com duração e resultado; exportar para OpenTelemetry só em build de desenvolvimento |
| Audit | `store.rs` | Cada correção aplicada: app, tipo, quando, versão do prompt e modelo; sem o texto por padrão |
| Identidade | sidecar + `log.rs` | Chave aleatória por sessão no sidecar; cada chamada marcada com motor, modelo e versão do prompt |
| Privacidade dos logs | `store.rs` | Só hashes e metadados por padrão; texto apenas no modo debug; retenção com prazo; botão "apagar histórico" |

### Ferramentas locais
| Referência | Equivalente local | Por quê |
|---|---|---|
| NeMo Guardrails | `protect.rs` + `guard.rs` + saída limitada por gramática | Regras específicas de correção, em Rust, sem runtime Python |
| Ragas | Eval próprio (precisão, recall, F0.5, latência) | Ragas mede RAG; aqui o problema é correção gramatical |
| Langfuse | `log.rs` no SQLite + painel de debug | Langfuse é servidor; os dados não podem sair da máquina |
| OpenTelemetry | crate `tracing` (exportação OTel só em dev) | Instrumentação padrão sem coletor rodando |

### Lacunas e tarefas
- [ ] `protect.rs`, `guard.rs`, logprobs e limites de confiança (fases 2 e 3).
- [ ] Router com plano B e circuit breaker (fase 4).
- [ ] Atalho global e menu na bandeja para pausar e retomar (nova, fase 4).
- [ ] Modo "só ortografia" que descarrega o modelo (nova, fase 5).
- [ ] Spans da crate `tracing` em cada etapa do gateway (nova, fase 3).
- [ ] Audit das correções aplicadas (nova, fase 7).
- [ ] Privacidade dos logs: hashes por padrão, texto só em debug, retenção, "apagar histórico" (nova, fase 4).
- [ ] Testes de injeção de prompt no eval: textos que tentam dar ordens ao modelo (nova, fase 2).

### Como medir
- Eval: nenhuma sugestão toca trecho protegido; textos com tentativa de injeção recebem só correções normais.
- Teste: o atalho global pausa em menos de um segundo, sem a janela aberta.
- Teste: com o modo debug desligado, nenhuma tabela do SQLite contém o texto digitado (busca por uma frase conhecida no arquivo).
- Teste: derrubar o sidecar três vezes seguidas abre o circuit breaker e a UI mostra o estado, sem um erro por frase.

### Riscos e decisões em aberto
- Guardas apertadas demais cortam acertos: o efeito de cada uma é medido no eval (fase 2) antes de ligar.

---

## 9. CI/CD

### O que a referência propõe
Commit → build → trava de eval → canary 5% → rollout completo, com rollback automático se a qualidade ou o custo caírem. Prompts e configurações versionados e publicados como código. Ferramentas: GitHub Actions ou Azure DevOps, Docker, Helm, ArgoCD.

### Leitura para o Grammish
**adapta.** Não há servidor para canary, Helm nem ArgoCD: o "deploy" é um instalador e uma atualização. O equivalente é GitHub Actions com trava de eval, instaladores assinados, e o atualizador do app fazendo o papel do canary e do rollback. Prompts, catálogo de modelos e limites de confiança já moram no repositório e ganham versão explícita.

### Estado atual
- Existe: um workflow que gera só o instalador do Windows (`.github/workflows/release-desktop.yml:17`, `:36`), embutindo a URL da API (`release-desktop.yml:39`), com um texto de release desatualizado ("sign in with the browser", `release-desktop.yml:44`), sempre como prerelease (`release-desktop.yml:46`).
- Existe: testes Go (`services/api/check_test.go`, `integration_test.go`, `secrets_test.go`) e um teste Rust de idioma (`apps/desktop/src-tauri/src/checker.rs:242`), nenhum rodando em CI.
- Existe: Docker só para a API e a web (`docker-compose.yml`, `services/api/Dockerfile`, `apps/web/Dockerfile`), a aposentar.
- Não existe: eval, assinatura, notarização, atualizador, job de macOS.
- Planejado: sidecar baixado no CI com checksum (fase 6), job macOS e notarização (fase 8).

### Desenho proposto
```
PR:      cargo test + clippy + tsc  →  eval rápido (subconjunto, modelo pequeno, CPU)  →  merge
Release: build Windows + macOS  →  sidecar de release fixada (checksum)  →  eval completo
         →  assinar / notarizar  →  publicar no canal beta  →  N dias  →  canal estável
```
- **Trava de eval:** o subconjunto roda em todo PR que mexe em `ai/`, prompts ou catálogo; o eval completo roda antes de cada release. Queda de precisão acima da tolerância bloqueia.
- **Canary local:** o atualizador do Tauri (`tauri-plugin-updater`) lê um manifesto estático publicado nos releases. O manifesto tem `rollout_pct`; o app compara com um número sorteado e guardado localmente na primeira execução, sem identificar a pessoa. Beta começa baixo e sobe.
- **Rollback:** tirar a versão do manifesto faz quem ainda não atualizou ficar onde está; para quem já atualizou, publicar a versão anterior com número maior. No app, um **rollback automático local**: se o novo modelo ou o novo sidecar falham no health check depois da atualização, o app volta ao modelo anterior, mantido até a nova versão provar que funciona.
- **Versão de prompt e modelo:** `ai/prompts/` e o catálogo têm versão própria; ela vai na chave do cache, no log e no audit.
- **Qualidade em produção:** sem telemetria. Só o que a pessoa optar por exportar (fase 5) alimenta o eval.

### Ferramentas locais
| Referência | Equivalente local | Por quê |
|---|---|---|
| GitHub Actions / Azure DevOps | GitHub Actions (já em uso) | Já existe o workflow |
| Docker | Nenhum no app | Docker só servia à API Go |
| Helm / ArgoCD | Atualizador do Tauri + manifesto com `rollout_pct` | Não há cluster; o "deploy" é a atualização do app |
| Rollback por métrica | Eval antes do release + rollback local do modelo | Sem telemetria, a qualidade é garantida antes de publicar |

### Lacunas e tarefas
- [ ] Workflow de PR com `cargo test`, clippy, `tsc` e o eval rápido (nova, fase 2).
- [ ] Release: sidecar com checksum, sem `GRAMMISH_API_URL`, texto corrigido (fase 6).
- [ ] Assinatura no Windows e job macOS com notarização (fase 8, assinatura do Windows nova).
- [ ] `tauri-plugin-updater` com canais beta e estável e `rollout_pct` (nova, fase 6).
- [ ] Rollback local do modelo e do sidecar quando o health check falha depois de atualizar (nova, fase 4).
- [ ] Versão explícita para prompts e catálogo (nova, fase 3).

### Como medir
- Um PR que piora a precisão no eval rápido fica vermelho.
- Uma release em beta com `rollout_pct` de 10 chega a cerca de 10% das instalações de teste.
- Corromper o arquivo do modelo novo faz o app voltar ao anterior sozinho, com o evento no log.

### Riscos e decisões em aberto
- Rodar o eval no CI com um modelo real deixa o CI lento e exige baixar o GGUF: cache do modelo no Actions, ou eval completo só localmente antes do release?
- Certificado de assinatura para o Windows: qual e quem mantém.

---

## Divergências com o plano

Nenhuma contradição com as decisões de `docs/plano-local.md`. Este estudo acrescentou itens que o plano não tinha, já incorporados nele em 2026-12-05:

1. Estado "app não compatível" na UI (ponto 1, fase 3).
2. IPC local autenticado, `grammish-mcp` e CLI (pontos 1 e 5, fase 5, opcional).
3. `ai/jobs.rs` com checkpoints no SQLite; o download do modelo como primeiro job (pontos 3 e 7, fases 4 e 5).
4. Cascata de modelos com regra de escalada medida (ponto 4, fases 2 e 4).
5. Princípio "o app nunca aplica nada sozinho" e reconfirmar o foco antes de digitar (ponto 5, fase 7).
6. TTL e teto de tamanho para cache e log (ponto 6, fase 4).
7. Rewrite assíncrono por evento e fila com três prioridades (ponto 7, fase 3).
8. Atalho global, bandeja, modo "só ortografia", spans de `tracing`, audit das correções, privacidade dos logs, testes de injeção no eval (ponto 8, fases 2 a 7).
9. Workflow de PR com eval rápido, atualizador com canais e `rollout_pct`, rollback local do modelo, versão explícita de prompts e catálogo (ponto 9, fases 2 a 6).

## Roteiro consolidado

| Fase do plano | Itens dos 9 pontos |
|---|---|
| 1. Gateway mínimo | 2: interface final do gateway, motor `legacy`, `AiError` |
| 2. Eval | 4: candidatos, escalada medida · 8: limites de confiança, injeção · 9: workflow de PR com eval rápido |
| 3. Caminho completo | 1: monitor por eventos, "app não compatível" · 2: context, cache, queue, policy · 7: fila com prioridade, rewrite por evento · 8: protect, guard, spans de `tracing` · 9: versão de prompts e catálogo |
| 4. Standalone | 2: registry, router, status · 3: download do modelo como job · 4: catálogo e perfis · 6: SQLite, TTL e teto · 7: supervisão do sidecar · 8: plano B, circuit breaker, atalho global, bandeja, privacidade dos logs · 9: rollback local do modelo |
| 5. Camada rápida e personalização | 1 e 5: IPC, `grammish-mcp`, CLI (opcionais) · 3: `ai/jobs.rs` · 6: glossário, regras, consistência · 8: modo "só ortografia" |
| 6. Aposentar a nuvem | 9: release sem API, sidecar com checksum, atualizador com canais |
| 7. Aplicar no campo | 1: overlay · 5: nunca aplica sozinho, verificação, foco reconfirmado · 8: audit das correções |
| 8. macOS | 1: monitor AX · 9: job macOS, notarização |

## Decisões em aberto

1. **Família de modelo e quantização por perfil**, com os números da fase 2 e a licença.
2. **Build de GPU no Windows:** só CPU, Vulkan ou CUDA opcional.
3. **BYOK para a nuvem:** manter `engines/remote.rs` como nível 3 da cascata (chave no keychain) ou ficar 100% local.
4. **Regras de gramática para pt-BR** além do modelo.
5. **O site:** só página de download ou remover `apps/web`.
6. **Meta de latência** do perfil mínimo.
7. **Exemplos dinâmicos e embeddings** (`sqlite-vec`), se o experimento da fase 5 mostrar ganho.
8. **Ajuste fino (LoRA)** de correção gramatical, se os modelos prontos não chegarem à precisão.
9. **MCP e CLI** na primeira versão local ou depois da fase 7.
10. **Orquestração com agentes:** algum recurso precisa de um supervisor com modelo, ou só os jobs?
11. **Nível 2 da cascata** no perfil mínimo: segundo modelo ou o mesmo com mais orçamento.
12. **Preempção do rewrite** em favor do check, ou dois slots no sidecar quando houver memória.
13. **Retenção** de cache e log.
14. **Eval no CI:** modelo em cache no Actions ou eval completo só antes do release.
15. **Certificado de assinatura do Windows.**
