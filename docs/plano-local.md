# Plano: Grammish 100% local

Objetivo: o Grammish roda inteiro no computador da pessoa, com um modelo de linguagem local, sem servidor, sem conta e sem internet depois de baixar o modelo.

## Decisões tomadas

| Tema | Decisão |
|---|---|
| API Go, Postgres, admin web | Aposentar. O núcleo vai para Rust, dentro do app Tauri. Dados locais em SQLite. |
| Runtime do modelo | O app traz o `llama-server` (llama.cpp) como sidecar e baixa o GGUF. Se Ollama ou LM Studio já estiverem rodando, pode usá-los. |
| Hardware | Adaptativo: detecta RAM e VRAM e escolhe um perfil de modelo. O mínimo suportado é CPU com 8 GB de RAM. |
| Plataformas | Windows e macOS. Linux fica fora por enquanto. |
| AI Gateway | Um módulo dentro do processo (`ai/`), com uma única chamada pública. Nada de serviço à parte (LiteLLM, Portkey): local e com um usuário só, seria mais um processo para iniciar e vigiar. |

## Estado da implementação (2026-12-05, branch `local-engine`)

Feito e testado aqui (testes do `grammish-core` no WSL, `llama-server` b13007 real e dicionários reais) ou compilado no CI do Windows (`check-desktop.yml`). Nada foi testado em apps reais do Windows nem num PC limpo.

| Fase | Feito | Não feito |
|---|---|---|
| 1 | Gateway (`check`, `rewrite`, `explain`, `status`), motores OpenAI-compatível e nuvem (Anthropic, OpenAI e Gemini direto do app), pacotes de prompt, `rewrite` portado, log de chamadas | Motor `legacy`: o app passou direto para o gateway |
| 2 | 170 casos sintéticos (en e pt-BR, limpos, injeção), binário `eval`, `RESULTS.md` com números medidos, formato A contra B, workflow `eval.yml` com piso de precisão em en (pt-BR só relatado: o 1.7B mede 0.60) | 300 a 500 casos; perfil mínimo de verdade; segunda quantização; logprobs e limite de confiança; cascata; teste de orçamento com tokenizador |
| 3 | `segment`, `diff`, `cache` (em memória), `context`, `protect`, `guard`, fila de uma chamada, prazos e nova tentativa, explicação sob demanda, estado "carregando", categoria no lugar do nome do app | `style` separado do `correct`; rewrite assíncrono com streaming; spans de `tracing` por etapa; monitor por eventos da UIA |
| 4 | `llama-server` empacotado (`scripts/fetch-llama.sh`, checksum), porta e chave aleatórias, reinício com espera crescente, Job Object, descarga por ociosidade (`--sleep-idle-seconds`), catálogo com hash, perfil por RAM, download retomável, tela de primeira execução, SQLite, disjuntor, painel de diagnóstico, bandeja e Ctrl+Alt+G | Detecção de VRAM e build com GPU; teste num PC limpo |
| 5 | Hunspell en-US e pt-BR (`spellbook`, licenças junto), dicionário pessoal, desligar por app, rejeitado 3 vezes some, modo só ortografia, ortografia e modelo deduplicados | Tela do glossário (a tabela existe); consistência do documento; exportação; `jobs.rs`; IPC, MCP e CLI |
| 6 | Sem `services/api`, `docker-compose.yml` e admin/login do site; landing e README reescritos; release baixa `llama-server` e dicionários com checksum | Eval completo bloqueando release; assinatura do instalador e do sidecar; canais e rollout do atualizador |
| 7 | Foco reconferido (`CompareElements`) antes do `SendInput`; audit no SQLite com hashes | Versão do prompt e do modelo no audit; teste no Notepad, Word, Chrome e Slack |
| 8 | Monitor AX (leitura do campo, sem campo de senha, pede permissão) e job `macos-latest` sem assinatura | Sublinhados e aplicar via AX; `llama-server` com Metal no pacote do Mac; assinatura e notarização; job de release |

Divergências deste plano:

- O núcleo está na crate `apps/desktop/core` (`grammish-core`), sem Tauri, e não em `src-tauri/src/ai/`: assim compila e roda os testes fora do Windows. O eval está em `apps/desktop/core/eval/`.
- O `llama-server` e as DLLs vão como `bundle.resources` (pasta `llama/`), não como `externalBin`: um mecanismo só, e as DLLs ficam ao lado do executável.
- As chaves próprias de nuvem continuam como opção (decisão em aberto 3, respondida): "Neste computador" é o padrão.
- O `Dockerfile` do site e o `.dockerignore` ficam: o site ainda precisa de hospedagem.

## Princípios

- O app continua funcionando entre uma fase e outra. O caminho pela nuvem só sai quando o gateway já o substitui em `checker.rs`.
- Cada fase tem um critério de saída que dá para verificar.
- Precisão vem antes de recall: falso positivo faz a pessoa desligar o app.
- Robustez vem de controlar o que entra no modelo e validar o que sai, não de modelo maior.
- Nada de RAG vetorial por padrão: a correção depende da frase e das vizinhas. Contexto extra vem por busca exata (glossário, regras) no SQLite. Embeddings só entram se o eval provar ganho.
- O `checker.rs` só conhece o gateway: não sabe qual motor respondeu, nem como.
- **O app nunca aplica nada sozinho:** toda escrita em outro app vem de um clique ou atalho da pessoa.
- **Privacidade também no disco:** cache, log e audit guardam hashes e metadados; o texto digitado só com o modo debug ligado.
- O estudo dos 9 pontos da arquitetura de referência está em `docs/ARCHITECTURE.md` (gerado por `/study-plan`); os itens dele já estão nas fases abaixo.

## Arquitetura alvo

```
Tauri app (um processo)
├── UI (React): painel, bandeja, atalho global, configurações, gerenciador de modelo, painel de debug, overlay (fase 7)
└── núcleo em Rust (apps/desktop/src-tauri/src/)
    ├── monitor/          UIA (Windows), AX (macOS), orientado a eventos
    ├── segment.rs        divide em frases, hash por frase
    ├── spell.rs          camada rápida: Hunspell en + pt-BR
    ├── store.rs          SQLite: configurações, cache, dicionário/glossário, rejeitados, log de chamadas
    ├── models.rs         catálogo de GGUF, download, SHA-256, perfil por hardware
    ├── checker.rs        recebe o texto do monitor, chama spell + gateway, manda para a UI
    └── ai/               AI Gateway
        ├── gateway.rs    ponto único: check, rewrite, explain; percorre o caminho todo
        ├── registry.rs   modelos e o que cada um suporta (contexto, tokenizador, versão do prompt)
        ├── router.rs     ordem dos motores, plano B, circuit breaker
        ├── policy.rs     prazo e novas tentativas por tipo de chamada
        ├── error.rs      erros num formato só para a UI
        ├── queue.rs      1 por vez; prioridade: campo em foco > rewrite/explain > jobs; cancelamento
        ├── jobs.rs       tarefas longas com etapas gravadas no SQLite (pausar, retomar, cancelar)
        ├── context.rs    monta o prompt dentro do orçamento de tokens
        ├── protect.rs    mascara URLs, emails, código, @menções, números, termos do glossário
        ├── diff.rs       frase corrigida → sugestões com offsets UTF-16
        ├── guard.rs      validação pós-modelo: tamanho, trechos protegidos, fatos, confiança
        ├── cache.rs      cache por frase (chave com versão do prompt e hash do modelo)
        ├── log.rs        tokens, latência, cache, motivo das rejeições, audit (spans da crate tracing)
        ├── prompts/      pacotes de prompt versionados (include_str!), um por tarefa:
        │   ├── correct/  ortografia + gramática por frase: small.<idioma>.md, examples.<idioma>.jsonl, large.md, pack.toml
        │   ├── style/    clareza + tom, segunda chamada, só com tom formal/casual ou a pedido
        │   ├── explain/  explicação sob demanda
        │   └── rewrite/  reescrita no tom escolhido
        └── engines/
            ├── mod.rs    trait Engine + Capabilities
            ├── openai.rs cliente compatível com OpenAI (llama-server, Ollama, LM Studio)
            ├── sidecar.rs inicia e supervisiona o llama-server
            └── remote.rs só se a decisão sobre BYOK mantiver a nuvem
```

### Caminho de uma frase dentro do gateway

```
gateway.check(frase, contexto)
 → cache? devolve
 → protect: trechos viram marcadores ⟦n⟧; glossário: termos que aparecem na frase
 → context: prompt dentro do orçamento (prefixo fixo + variáveis)
 → queue → router escolhe o motor (capacidades, saúde) → policy aplica prazo
 → motor (saída limitada por gramática, logprobs se houver)
 → diff → guard (tamanho, trechos protegidos, fatos, confiança)
 → filtro pessoal (dicionário, rejeitados) → cache → log
 → Result<Vec<Suggestion>, AiError>
```

### Interface do gateway

```rust
pub struct Gateway { /* registry, router, queue, cache, store, log */ }

impl Gateway {
    pub async fn check(&self, req: CheckRequest) -> Result<Vec<Suggestion>, AiError>;
    pub async fn rewrite(&self, req: RewriteRequest) -> Result<Rewrite, AiError>;
    pub async fn explain(&self, req: ExplainRequest) -> Result<String, AiError>;
    pub fn status(&self) -> GatewayStatus; // motor ativo, modelo, saúde, carregando
}

pub trait Engine: Send + Sync {
    fn id(&self) -> &str;
    async fn capabilities(&self) -> Capabilities; // descoberto ao conectar
    async fn generate(&self, req: GenRequest, cancel: CancellationToken) -> Result<GenOutput, EngineError>;
    async fn tokenize(&self, text: &str) -> Option<Vec<u32>>;
    async fn health(&self) -> Health;
}

pub struct Capabilities {
    json_schema: bool,   // saída limitada por schema/gramática
    logprobs: bool,      // probabilidades dos tokens
    tokenize: bool,      // contagem exata de tokens
    prompt_cache: bool,  // reaproveita o prefixo
    max_ctx: u32,
}

pub enum AiError { ModelLoading, Unavailable, Timeout, OutOfMemory, Refused, BadOutput, Cancelled }
```

## Fase 0: preparação

- [ ] **Decisão sua:** há 17 arquivos com mudanças não commitadas, vários em código que este plano vai remover. Faça commit ou stash antes de começar a reestruturar.
- [ ] Criar uma branch de trabalho (`local-engine`).

**Critério de saída:** a árvore está limpa e a branch existe.

## Fase 1: gateway mínimo e motor local (provar a latência)

Meta: o app checa texto através do gateway, usando um `llama-server` ou um Ollama rodando à mão, ainda com o formato atual (lista de trechos).

- [ ] `ai/gateway.rs`: a interface pública (`check`, `rewrite`, `explain`, `status`), por enquanto sem fila, cache nem validação, mas já com a assinatura final. O `checker.rs` e o comando `rewrite` da UI passam a chamar só o gateway.
- [ ] `ai/engines/mod.rs`: trait `Engine` e `Capabilities`; tipos `GenRequest`, `RawSuggestion` e `Suggestion`.
- [ ] `ai/engines/openai.rs`: cliente de Chat Completions com `base_url` configurável. Usar `response_format` com `json_schema`: o llama-server o converte em gramática, e o Ollama aceita via `format`.
- [ ] `ai/error.rs`: o enum `AiError` mapeado para os estados da UI, substituindo o `ApiError` do `client.rs` no caminho local.
- [ ] Portar do Go para Rust, com os testes:
  - `resolveOffsets`, `overlaps`, `utf16Len` e `truncate` (`services/api/check.go`, `check_test.go`);
  - `userMessage`, `escapeTags` e os dois schemas (`services/api/prompt.go`);
  - `prompts/check.md` e `prompts/rewrite.md`, movidos para `src-tauri/src/ai/prompts/` como `correct/large.md` (o check atual, para modelo grande) e `rewrite/large.md`.
- [ ] **Pacotes de prompt** (`ai/prompts/<tarefa>/pack.toml`): versão, variantes por porte de modelo e idioma, arquivos de sistema e de exemplos, template da mensagem do usuário, schema de saída, amostragem (temperatura, top_k, stop) e orçamento de tokens. O código lê o pacote em vez de ter `MaxTokens` e schemas espalhados. O primeiro pacote, `correct/` para inglês e modelo pequeno, já está escrito.
- [ ] Os exemplos do pacote entram como pares user/assistant no prefixo fixo, renderizados com o mesmo template da mensagem real.
- [ ] Portar também o **rewrite**: `client::rewrite` é chamado pela UI.
- [ ] Um motor provisório `legacy` que chama a API Go atual, para o app continuar funcionando até a fase 6. A escolha entre `local` e `legacy` é por configuração.
- [ ] Registrar no log a latência de cada chamada: tokens de prompt, tokens gerados e tempo total.

**Critério de saída:** com o Ollama e um modelo de 3 a 4B, o Notepad recebe sugestões pelo gateway sem a API Go rodando, e há números de latência medidos numa máquina só com CPU.

## Fase 2: conjunto de avaliação

Meta: escolher modelo, quantização, prompt e formato de saída com números, não no olho.

- [ ] `apps/desktop/src-tauri/eval/`: entre 300 e 500 casos em JSONL, com en e pt-BR equilibrados. Cada caso traz o texto, as correções esperadas e os **casos limpos**, em que nada deve ser marcado.
- [ ] Um binário `cargo run --bin eval -- --engine <url> --model <nome>` que **chama o próprio gateway** (o mesmo caminho do app, com as validações). Ele mede precisão, recall, F0.5 e latência p50/p95, e mostra o resultado separado por idioma e por tipo.
- [ ] Comparar os dois formatos de saída:
  - **A:** o atual, uma lista de pares original e correção;
  - **B:** o modelo devolve a frase corrigida e o diff é calculado localmente.
- [ ] Testar de 3 a 4 modelos candidatos em 2 quantizações no **perfil mínimo de CPU**, não na máquina de desenvolvimento.
- [ ] O pt-BR é critério eliminatório: um modelo que vai mal em pt-BR fica fora.
- [ ] Coletar os logprobs dos tokens editados (`n_probs`) e calibrar um limite de confiança por perfil, mirando precisão. Calibrar também um limite mais conservador para motores **sem** logprobs.
- [ ] Medir o efeito de cada guarda da fase 3 (quantos acertos e quantos falsos positivos cada uma corta).
- [ ] O eval vira trava de regressão: toda mudança de prompt, modelo ou guarda roda nele, e uma queda de precisão bloqueia a mudança.
- [ ] Cada versão de pacote de prompt passa pelo eval (precisão, F0.5, latência por idioma); uma versão nova só entra se não piorar a precisão. Cada pacote tem um `CHANGELOG.md` com o que mudou e o efeito medido.
- [ ] Comparar o pacote `correct/small` (instruções curtas + exemplos) com o `correct/large` (o check atual) nos modelos candidatos.
- [ ] Escrever `correct/small.pt-BR.md` e `examples.pt-BR.jsonl` (crase, acentos, concordância, regência, texto limpo, injeção).
- [ ] Testes de ouro: 20 a 30 frases fixas por idioma com a saída exata esperada, rápidos o bastante para todo PR.
- [ ] Teste de orçamento no CI: o prefixo de cada variante (sistema + exemplos), contado com o tokenizador real, não passa do `prefix_max_tokens` do pacote.
- [ ] Casos de injeção de prompt no eval: textos que tentam dar ordens ao modelo devem receber só correções normais.
- [ ] Cascata de modelos: medir se escalar do modelo pequeno (nível 1) para um maior ou um prompt mais longo (nível 2) nas frases de baixa confiança melhora a precisão o bastante para pagar a latência.
- [ ] Workflow de PR no GitHub Actions: `cargo test`, clippy, `tsc` e o eval rápido (subconjunto, modelo pequeno, CPU) em todo PR que mexe em `ai/`, prompts ou catálogo.

**Critério de saída:** uma tabela em `eval/RESULTS.md` define o modelo padrão de cada perfil, o formato de saída e os limites de confiança.

## Fase 3: o caminho completo dentro do gateway

Meta: checar só o que mudou, com tokens controlados e saída validada, rápido o bastante para CPU.

- [ ] `segment.rs`: divide o texto em frases, em en e pt-BR, cuidando de abreviações, listas e quebras de linha. Só as frases novas ou alteradas vão ao gateway; as offsets são remapeadas para o texto completo.
- [ ] `ai/diff.rs` (se o formato B vencer): diff por palavra entre a original e a corrigida, agrupado em sugestões com offsets UTF-16. Diffs grandes demais contam como reescrita e são descartados ou marcados como clareza.
- [ ] `ai/cache.rs`: cache por frase, primeiro em memória e na fase 4 no SQLite. A chave é o hash da frase + versão do prompt + hash do modelo + tom + idioma: trocar modelo ou prompt renova o cache sozinho.
- [ ] `ai/context.rs`, **orçamento de tokens**:
  - contar com o tokenizador real (`Engine::tokenize`, o `/tokenize` do llama-server) e, se o motor não tiver, estimar com margem;
  - limites por chamada, definidos no `pack.toml`, por exemplo: prefixo fixo (sistema + exemplos) até ~900, pago uma vez graças ao cache de prompt; contexto (frase anterior) até ~150; frase-alvo até ~120;
  - saída máxima calculada pela entrada (~1,3 × frase + 20), não 4096;
  - frase acima do limite é dividida em orações ou pulada;
  - prompt de sistema byte a byte idêntico, com tudo o que varia (tom, idioma, termos) depois, para o cache de prompt reaproveitar o prefixo;
  - `n_ctx` pequeno (2048 a 4096) para reduzir a memória do KV cache.
- [ ] `ai/protect.rs`: URLs, emails, código, @menções, números e palavras do dicionário pessoal viram marcadores `⟦n⟧` antes do envio e voltam depois. Uma resposta que perde ou altera um marcador é descartada.
- [ ] `ai/guard.rs`, rejeita a sugestão quando:
  - a edição é grande demais (proporção de distância de edição) e vira reescrita;
  - toca um trecho protegido;
  - muda o idioma, números ou nomes próprios;
  - o trecho original não existe no texto;
  - a confiança (logprobs) fica abaixo do limite calibrado na fase 2, ou o limite conservador se o motor não tiver logprobs.
- [ ] `ai/queue.rs`: um pedido por vez; uma edição nova cancela o pedido em andamento do mesmo campo (via `CancellationToken` até o motor). Três prioridades: check do campo em foco > rewrite e explain > etapas de jobs.
- [ ] `rewrite` assíncrono: devolve um id na hora, progresso e resultado chegam por evento, e a UI pode cancelar.
- [ ] Spans da crate `tracing` em cada etapa do gateway (duração e resultado); exportação para OpenTelemetry só em build de desenvolvimento.
- [ ] Versão explícita para `ai/prompts/` e o catálogo de modelos, usada na chave do cache, no log e no audit.
- [ ] Estado "app não compatível" na UI quando o campo em foco não expõe texto pela acessibilidade.
- [ ] `ai/policy.rs`, prazo e novas tentativas por tipo de chamada:
  - `check`: prazo curto, nenhuma nova tentativa (a próxima edição dispara outro);
  - `rewrite` e `explain`: prazo maior, uma nova tentativa.
- [ ] Explicação sob demanda: `gateway.explain(original, replacement, contexto)` roda quando a pessoa abre a sugestão, em vez de ser gerada em todo check.
- [ ] **Separar correção de estilo:** `correct` roda em toda frase alterada, com temperatura 0 e prompt curto; `style` (clareza e tom) roda numa segunda chamada, só com tom formal ou casual ou a pedido, com prioridade menor na fila.
- [ ] **Um prefixo por idioma:** as regras de pt-BR só entram em texto pt-BR. Cada prefixo fica fixo e é reaproveitado pelo cache de prompt (um slot do `llama-server` por idioma, se houver memória).
- [ ] **Tirar do prompt as regras que o código garante:**
  - nomes, URLs, @menções, código e números: `protect.rs` e `guard.rs`;
  - última palavra ainda sendo digitada: o `checker` corta a palavra incompleta antes de enviar;
  - pontuação final em chat: filtro depois do modelo;
  - limite de sugestões, ordem e sobreposição: código;
  - variante americana ou britânica: dado de consistência do documento;
  - outro idioma: já filtrado no app.
- [ ] **Contexto melhor:** o código manda a categoria do app (`chat`, `email`, `document`, `ticket`, `code`, `other`) em vez do nome do executável, e a frase anterior marcada como contexto, que não é corrigida.
- [ ] Tipo da sugestão inferido do diff quando possível (acento ou poucas letras trocadas = ortografia); o modelo só classifica o resto, ou o `explain` faz isso sob demanda.
- [ ] Rewrite: dividir por parágrafo em texto longo, resposta em streaming, e conferir no `guard.rs` que números, links e @menções sobreviveram.
- [ ] **Degradar em vez de falhar:** com `AiError::ModelLoading` ou `Unavailable`, a ortografia continua e a UI mostra "modelo carregando", não um erro.
- [ ] `ai/log.rs`: tokens de entrada e saída, latência, motor usado, acerto de cache e motivo de cada rejeição. Na fase 4 vai para o SQLite, com um painel de debug no app.
- [ ] Monitor do Windows orientado a eventos (FocusChanged e TextChanged da UIA), com o polling de 400 ms só como fallback.

**Critério de saída:** editar uma frase num texto de 3000 caracteres gera um check de uma frase só, nenhuma sugestão toca um trecho protegido no eval, e a latência p95 no perfil de CPU fica abaixo da meta definida na fase 2.

## Fase 4: motores, roteamento e armazenamento (standalone de verdade)

Meta: instalar o app e usar, sem nada mais instalado, com o gateway aguentando falhas do motor.

- [ ] **Sidecar** (`ai/engines/sidecar.rs`):
  - `bundle.externalBin` no `tauri.conf.json`, com o binário do `llama-server` sufixado pelo target triple;
  - `tauri-plugin-shell` e as permissões em `capabilities/default.json`;
  - porta livre aleatória, bind em `127.0.0.1`, `--parallel 1` e `--api-key` aleatório por sessão;
  - health check em `/health`, reinício com backoff quando cai, e aquecimento ao iniciar;
  - **matar o filho se o app morrer:** Job Object com `KILL_ON_JOB_CLOSE` no Windows, grupo de processos e vigia do processo pai no macOS;
  - descarregar o modelo depois de N minutos parado e recarregar sob demanda.
- [ ] **Detectar o que cada motor suporta** (`Engine::capabilities`): ao conectar, o gateway testa saída por schema, logprobs, `/tokenize` e cache de prompt, e grava o resultado no `registry`. O `context` e o `guard` se ajustam a isso.
- [ ] `ai/registry.rs`: liga o catálogo de `models.rs` aos motores. Para cada modelo: contexto máximo, tokenizador, capacidades, perfil de hardware, versão do prompt e limites de confiança.
- [ ] `ai/router.rs`:
  - **ordem dos motores:** sidecar → runtime externo (Ollama ou LM Studio detectados em `localhost`) → nuvem, só se a decisão sobre BYOK a mantiver;
  - **circuit breaker:** depois de N falhas seguidas, o motor fica fora por um tempo crescente, e um health check o traz de volta, sem esperar o prazo esgotar a cada frase;
  - a troca de motor vai para o log e para `gateway.status()`;
  - **cascata:** Hunspell → modelo do perfil (nível 1) → nível 2 só nas frases abaixo do limite de confiança, em rewrite e clareza, ou por pedido explícito, conforme medido na fase 2. No perfil mínimo, o nível 2 é o mesmo modelo com mais orçamento, para não carregar dois modelos.
- [ ] **Rollback local do modelo:** depois de uma atualização do modelo ou do sidecar, o anterior fica guardado até o novo passar no health check; se falhar, o app volta ao anterior sozinho e registra no log.
- [ ] **Kill switch:** atalho global (`tauri-plugin-global-shortcut`) e menu na bandeja para pausar e retomar na hora, sem abrir a janela.
- [ ] **Modelos** (`models.rs`):
  - um catálogo embutido com nome, URL, SHA-256, tamanho, RAM mínima e licença;
  - detecção de RAM e VRAM e escolha do perfil;
  - download retomável para `app_data_dir/models` com verificação do hash, rodando como o primeiro job de `ai/jobs.rs` (sobrevive a fechar o app);
  - tela de primeira execução com o download, a escolha de perfil e a licença do modelo.
- [ ] **Armazenamento** (`store.rs`, SQLite com `rusqlite` e WAL):
  - configurações, cache por frase com TTL, dicionário pessoal, glossário, sugestões ignoradas, apps desativados e log de chamadas (com rotação);
  - migração do `settings.json` atual na primeira execução;
  - tabela `jobs` para as tarefas longas;
  - TTL e teto de tamanho para cache e log, com limpeza automática.
- [ ] **Privacidade dos logs:** por padrão, cache, log e audit guardam só hashes e metadados; o texto aparece apenas com o modo debug ligado; retenção com prazo; botão "apagar histórico".
- [ ] **Limpeza do `client.rs`:** sai o fluxo de token, sai o `install.json`, saem `ApiError::DailyLimit`, `RateLimited` e `GRAMMISH_API_URL`, e saem os estados correspondentes no `App.tsx`. A UI passa a mostrar só os estados do `AiError` e do `gateway.status()`.
- [ ] Painel de debug no app: motor ativo, capacidades, saúde, as últimas chamadas e os motivos de rejeição.

**Critério de saída:** num Windows limpo, sem Ollama, o app é instalado, baixa o modelo e funciona com a internet desligada. Matar o `llama-server` na mão faz o gateway reiniciá-lo (ou passar ao próximo motor) sem erro na UI, e matar o app não deixa processo órfão.

## Fase 5: camada rápida e personalização

- [ ] `spell.rs`: Hunspell en-US e pt-BR (crate `spellbook` em Rust puro, ou bindings), com marcação instantânea antes do gateway.
- [ ] Dicionário pessoal e "ignorar" valendo tanto para o Hunspell quanto para o gateway (filtro pessoal).
- [ ] Desativar por app, configurável no painel.
- [ ] Sugestões do Hunspell e do gateway no mesmo trecho são deduplicadas, e o gateway vence.
- [ ] **Glossário pessoal** (nomes, jargão, produtos), no SQLite: busca exata pelas palavras da frase, e só os termos que aparecem nela entram no `context`. O `protect` os mascara, e as sugestões que os tocariam são filtradas.
- [ ] **Ciclo de feedback local:** aceitar e rejeitar sugestões fica registrado. Um padrão rejeitado repetidas vezes vira regra fixa ("nunca trocar X por Y"), aplicada no filtro pessoal.
- [ ] **Consistência no documento:** extrair do texto alguns dados (inglês americano ou britânico, termos repetidos) e passá-los ao `context` como contexto curto, sem RAG.
- [ ] Exportação opcional das rejeições e aceitações, anonimizadas, para crescer o conjunto de testes.
- [ ] Modo "só ortografia": desliga a IA e descarrega o modelo, mantendo o Hunspell.
- [ ] `ai/jobs.rs`: pausar, retomar e cancelar; ao reabrir o app, jobs em andamento voltam como pausados. Etapas rodam na fila com a prioridade mais baixa.
- [ ] Opcional, conforme decisão em aberto: IPC local autenticado do gateway (named pipe no Windows, socket Unix no macOS, com token na pasta do app), `grammish-mcp` com `check` e `rewrite` **somente de leitura** e CLI `grammish check <arquivo>`. Todos usam o gateway do app aberto, nunca um modelo próprio.
- [ ] Experimento, só se o eval mostrar ganho: exemplos dinâmicos (2 ou 3 correções aceitas mais parecidas com a frase). Eles quebram parte do cache do prompt, então só entram com números.

**Critério de saída:** um erro de digitação aparece em menos de 100 ms, as palavras do dicionário e do glossário nunca são marcadas, e uma sugestão rejeitada 3 vezes deixa de aparecer.

## Fase 6: aposentar a nuvem

- [ ] Remover o motor provisório `legacy` do gateway.
- [ ] Remover `services/api/`, `docker-compose.yml`, `.dockerignore` e as chaves do `.env.example`.
- [ ] Em `apps/web`: remover `admin/`, `login/`, `AuthForm`, `ProviderPicker`, `lib/api.ts` e `lib/auth.tsx`.
- [ ] Na landing, trocar o link `services/api/prompts/` (`apps/web/src/app/page.tsx:81`) por `apps/desktop/src-tauri/src/ai/prompts/` e reescrever o texto para "roda no seu computador".
- [ ] Reescrever o README: estrutura, como rodar, como funciona, limitações.
- [ ] Release do Windows: tirar `GRAMMISH_API_URL`, corrigir o texto "sign in with the browser" e baixar o `llama-server` da release fixada do llama.cpp, com checksum, antes do build.
- [ ] Eval completo antes de cada release; queda de precisão bloqueia a publicação.
- [ ] Assinatura do instalador e do sidecar no Windows.
- [ ] Atualizador (`tauri-plugin-updater`) com canais beta e estável. O manifesto estático tem `rollout_pct`, comparado com um número sorteado e guardado localmente na primeira execução (sem identificar a pessoa). Rollback: tirar a versão do manifesto, ou publicar a anterior com número maior.

**Critério de saída:** o repositório não tem Go nem Postgres, e o CI gera o instalador do Windows com o sidecar.

## Fase 7: aplicar a correção no campo

- [ ] Nada é aplicado sem um clique ou atalho da pessoa sobre uma sugestão visível.
- [ ] Antes de aplicar, conferir que o texto em `[start, end)` ainda é igual ao `original`. Se não for, recalcular ou descartar.
- [ ] Reconfirmar, imediatamente antes de digitar, que o foco ainda está no mesmo campo da sugestão: o `SendInput` digita onde estiver o foco.
- [ ] Audit de cada correção aplicada no SQLite: app, tipo, quando, versão do prompt e do modelo, sem o texto por padrão.
- [ ] Windows: selecionar o range via `TextPattern` e digitar a correção via `SendInput`, o que preserva o desfazer e a formatação. `ValuePattern.SetValue` fica só como fallback para campos simples.
- [ ] Overlay com sublinhados (janela transparente que deixa passar os cliques, posicionada pelo `BoundingRectangles` dos ranges).

**Critério de saída:** aplicar uma sugestão funciona no Notepad, no Word, no Chrome e no Slack, e o Ctrl+Z desfaz a correção.

## Fase 8: macOS

Isto não é uma portabilidade: é trabalho novo.

- [ ] Monitor AX (`monitor/macos.rs`): `AXFocusedUIElement`, `AXValue`, `AXSelectedTextRange` e observers do `AXObserver`.
- [ ] Permissão de acessibilidade com `AXIsProcessTrustedWithOptions` e uma tela explicando como liberar.
- [ ] Sidecar com Metal: o `llama-server` para macOS arm64, e x64 se fizer sentido.
- [ ] Assinatura e notarização do app **e do sidecar**: sem elas a permissão de acessibilidade não persiste entre versões.
- [ ] Job `macos-latest` no `release-desktop.yml`.
- [ ] Aplicar a correção via AX (`AXSelectedText`) na fase 7.

**Critério de saída:** um `.dmg` notarizado funciona no Notes, no Slack e no Chrome, e a permissão sobrevive a uma atualização.

## Riscos

| Risco | Mitigação |
|---|---|
| A latência na CPU fica alta demais | Checar só a frase alterada, cache, prompt curto e modelo de 1 a 3B no perfil mínimo. A camada rápida cobre o intervalo. |
| Modelo pequeno ruim em pt-BR | Critério eliminatório na fase 2. Considerar um modelo diferente por idioma (o `registry` permite). |
| Motores diferentes, capacidades diferentes | O gateway detecta as capacidades e ajusta `context` e `guard`. O eval roda em cada motor suportado. |
| Não há regras de gramática locais para pt-BR | O LanguageTool exige JRE (vai contra o standalone) e o `nlprule` é só inglês. No começo, Hunspell mais LLM. |
| Tamanho do instalador e da build de GPU | A build CUDA é enorme. Preferir Vulkan ou CPU no Windows e Metal no macOS. O modelo é baixado à parte. |
| Antivírus e SmartScreen marcam o sidecar | Assinar o instalador e o binário do sidecar. |
| Processo órfão segurando a GPU | Job Object (Windows) e vigia do processo pai (macOS), testados na fase 4. |

## Decisões em aberto

1. **Família de modelo** (por exemplo Qwen, Gemma, Llama, Phi): decidir com os números da fase 2, olhando também a licença.
2. **Build de GPU no Windows:** só CPU, Vulkan ou CUDA opcional.
3. **BYOK para a nuvem:** manter `ai/engines/remote.rs` como último motor do router (com a chave no keychain do sistema via crate `keyring`) ou ficar 100% local.
4. **Regras de gramática para pt-BR** além do LLM.
5. **O site:** manter só como página de download (estática) ou remover `apps/web`.
6. **Meta de latência** do perfil mínimo (por exemplo, p95 abaixo de 1,5 s por frase).
7. **Exemplos dinâmicos e embeddings:** se o experimento da fase 5 mostrar ganho, decidir se vale trazer um modelo de embeddings junto.
8. **Ajuste fino (LoRA) de correção gramatical:** alternativa ao RAG para "ensinar" o modelo, se os modelos prontos não atingirem a precisão desejada.
9. **MCP e CLI:** na primeira versão local ou só depois da fase 7.
10. **Orquestração com agentes:** algum recurso precisa de um supervisor com modelo, ou bastam os jobs?
11. **Preempção do rewrite** em favor do check, ou dois slots no sidecar quando houver memória.
12. **Retenção** de cache e log.
13. **Eval no CI:** modelo em cache no Actions, ou eval completo só localmente antes do release.
14. **Certificado de assinatura do Windows:** qual e quem mantém.
15. **Idioma das instruções dos prompts pequenos:** em inglês para os dois idiomas (com exemplos em cada idioma), ou instruções em português no pacote pt-BR. Decidir no eval.
