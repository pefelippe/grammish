---
name: study-plan
description: Estuda a arquitetura do Grammish contra os 9 pontos de uma arquitetura de referência de IA (channels, AI gateway, orquestração, modelos, tools, conhecimento e memória, backbone assíncrono, camada de confiança, CI/CD) e gera docs/ARCHITECTURE.md, um documento detalhado que ataca cada ponto com o estado atual no código, o desenho proposto para rodar 100% local, lacunas, tarefas e como medir, e depois incorpora as tarefas novas em docs/plano-local.md para implementar. Use quando o usuário rodar /study-plan ou pedir para estudar, atualizar ou regenerar o documento de arquitetura.
argument-hint: "[número do ponto, 1-9, para refazer só essa seção]"
disable-model-invocation: true
---

# /study-plan

Gera `docs/ARCHITECTURE.md`: o estudo detalhado do Grammish frente aos 9 pontos de `reference/nine-points.md`, com o objetivo de ter uma IA robusta rodando inteira no computador da pessoa. Depois **leva o resultado para `docs/plano-local.md`**, o plano de implementação: o estudo só termina quando cada tarefa nova está numa fase do plano.

O documento é escrito em **português do Brasil**, como o plano (o README é em inglês).

## Regras de custo

- Faça tudo nesta conversa. Não lance subagentes, workflows nem tarefas em segundo plano.
- Leituras estreitas: `grep -n`, `sed -n 'a,bp'`, cabeçalhos de arquivo. Nunca despeje arquivos inteiros grandes nem lockfiles.
- Rode uma vez, escreva o documento, faça a checagem do passo 5 e pare. Não repita o ciclo por conta própria.

## Argumento

- Sem argumento: gera o documento inteiro.
- Com um número de 1 a 9: lê o `docs/ARCHITECTURE.md` existente e reescreve **só** a seção daquele ponto e a linha dele na tabela-resumo, mantendo o resto. Se o arquivo não existir, gere o documento inteiro.

## Passo 1: ler as fontes

Leia, nesta ordem:

1. `reference/nine-points.md` (nesta pasta): os 9 pontos, as ferramentas da referência e a leitura local de cada um.
2. `docs/plano-local.md`: decisões tomadas, arquitetura alvo, fases, riscos e decisões em aberto. Ele é a fonte das decisões; não as contradiga sem apontar a divergência.
3. `README.md`: o estado descrito para o usuário.
4. `git status --short` e `git log --oneline -5`: o que mudou desde o plano.

## Passo 2: levantar o estado atual no código

Para cada ponto, descubra o que **existe hoje** no repositório, com evidência. Use as pistas de "Onde olhar" em `reference/nine-points.md` e confirme com `grep -n` ou `ls`. Exemplos do que procurar:

- `apps/desktop/src-tauri/src/` (checker, client, monitor, e `ai/` quando existir);
- `services/api/` (enquanto existir: gateway antigo, provedores, prompts, limites);
- `.github/workflows/`, `apps/desktop/src-tauri/tauri.conf.json`, `capabilities/`;
- `eval/`, testes (`*_test.go`, `#[cfg(test)]`).

Anote cada fato com o caminho `arquivo:linha`. Se algo do plano ainda não foi feito, diga "planejado, fase N", não "existe".

## Passo 3: analisar cada ponto

Para cada um dos 9 pontos, decida e justifique:

- **Veredito:** `adota` (vale como na referência), `adapta` (a ideia vale, a ferramenta não) ou `não se aplica`, sempre com o porquê no contexto de um app desktop, de um usuário, sem servidor.
- **Equivalente local** de cada ferramenta de nuvem da referência (ou "nenhum, porque...").
- **Lacunas:** o que falta no código e no plano. Compare com `docs/plano-local.md` e registre o que o plano não cobre.

Não invente: números de latência, versões, capacidades de runtimes e nomes de crates só entram se vierem do código, do plano ou de algo que você verificou. Quando não souber, escreva como pergunta em "Decisões em aberto".

## Passo 4: escrever `docs/ARCHITECTURE.md`

Use exatamente esta estrutura:

```markdown
# Arquitetura do Grammish

> Gerado por /study-plan em <data>, a partir do commit <hash curto>. Fontes: docs/plano-local.md, código.

## Visão geral
<3 a 6 frases: o que o app faz, a decisão de rodar 100% local, e o que torna a IA robusta aqui.>

## Restrições que moldam tudo
<lista curta: um usuário, sem servidor, CPU como mínimo, Windows e macOS, privacidade do texto digitado, latência por frase.>

## Diagrama geral
<bloco de texto com os componentes (monitor, checker, ai/ gateway, motores, SQLite, UI) e o caminho de uma frase.>

## Os 9 pontos em resumo
| # | Ponto | Referência (nuvem) | No Grammish | Veredito | Estado | Fase |
|---|---|---|---|---|---|---|

## 1. Channels
### O que a referência propõe
### Leitura para o Grammish
### Estado atual
### Desenho proposto
### Ferramentas locais
### Lacunas e tarefas
### Como medir
### Riscos e decisões em aberto

## 2. AI Gateway
<mesmas subseções>

... até ## 9. CI/CD

## Divergências com o plano
<contradições com as decisões do plano (que exigem decisão do usuário), e a lista numerada dos itens novos que este estudo levou para o plano, cada um com o ponto e a fase. "Nenhuma" se não houver.>

## Roteiro consolidado
<tabela: fase do plano → itens dos 9 pontos que entram nela.>

## Decisões em aberto
<lista numerada, juntando as de cada ponto e as do plano, sem repetir.>
```

Regras de conteúdo de cada seção:

- **O que a referência propõe:** 1 a 3 linhas e as ferramentas citadas.
- **Leitura para o Grammish:** o veredito em negrito e o porquê.
- **Estado atual:** só fatos, com `arquivo:linha`. Separe "existe" de "planejado (fase N)".
- **Desenho proposto:** componentes, arquivos (`ai/...`), interfaces e fluxo. Trechos de código Rust curtos só quando esclarecem um contrato.
- **Ferramentas locais:** tabela "ferramenta da referência → equivalente local → por quê".
- **Lacunas e tarefas:** checklist `- [ ]`, cada item com a fase do plano em que entra, ou "nova".
- **Como medir:** critérios verificáveis (um teste, um número no eval, um comportamento observável).
- **Riscos e decisões em aberto:** só os deste ponto.

Escreva para alguém que vai implementar: concreto, sem jargão de marketing, sem repetir a mesma ideia em várias seções (referencie a seção onde ela está).

## Passo 4b: levar para o plano

Edite `docs/plano-local.md` (com edições pontuais, nunca reescrevendo o arquivo inteiro) para que cada tarefa marcada como "nova" em "Lacunas e tarefas" entre como item `- [ ]` na fase indicada:

- Itens que já existem no plano não são duplicados: complete o texto do item existente, se faltar algo.
- Princípios novos (por exemplo "o app nunca aplica nada sozinho") vão para "Princípios"; módulos novos, para a árvore de "Arquitetura alvo".
- Decisões em aberto novas vão para o fim da lista numerada de "Decisões em aberto", sem repetir as existentes.
- Garanta que "Princípios" tenha uma linha apontando para `docs/ARCHITECTURE.md` como o estudo de origem.
- **Não mude decisões tomadas** nem remova itens do plano. Uma contradição com uma decisão do plano fica só em "Divergências com o plano" e na resposta final, para o usuário decidir.
- Com argumento (um ponto só), leve apenas as tarefas novas daquele ponto.

## Passo 5: checar antes de terminar

1. As 9 seções existem, cada uma com as 8 subseções, e a tabela-resumo tem 9 linhas.
2. Cada caminho citado em "Estado atual" existe: extraia os caminhos do documento e confirme com `ls` ou `grep` (uma passada só). Caminhos de módulos planejados (`ai/...`, `eval/`, `store.rs`...) podem não existir, desde que estejam como "planejado" ou em "Desenho proposto". Corrija ou remova os demais.
3. As decisões tomadas em `docs/plano-local.md` aparecem iguais, ou a diferença está em "Divergências com o plano".
4. Nenhum serviço de nuvem (Kafka, Kubernetes, Postgres, Redis, Neo4j, Qdrant, Langfuse) aparece como parte do desenho local sem estar marcado como não adotado ou opcional.
5. Toda tarefa "nova" do documento aparece em `docs/plano-local.md` (busque uma palavra-chave de cada com `grep -n`).

## Passo 6: responder

Responda em poucas linhas: os dois arquivos alterados, o veredito de cada ponto numa linha, o que entrou em cada fase do plano, as lacunas mais importantes (no máximo 5) e as contradições que pedem decisão do usuário. Não cole o documento na conversa.
