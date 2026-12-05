# Resultados do eval

Só números medidos. Cada linha diz a máquina, o modelo, o formato e os casos.

## Casos

`cases.jsonl`: 170 casos **sintéticos**, escritos à mão para este eval (não vêm de texto real de usuários).

| idioma | limpos | com erro | injeção |
|---|---|---|---|
| en | 40 | 40 | 5 |
| pt-BR | 42 | 38 | 5 |

Cada caso traz `text` e `gold` (o texto corrigido). As correções esperadas saem do diff entre os dois (`ai/diff.rs`), e uma sugestão conta como acerto quando cobre a mesma região e leva ao mesmo texto. Os casos limpos medem alarme falso. A meta do plano é de 300 a 500 casos; faltam casos reais e mais variedade, principalmente em pt-BR.

## Máquina

WSL2 no Windows, AMD Ryzen 9 5900XT, 6 vCPU dados ao WSL, 31 GB de RAM, só CPU. **Não é o perfil mínimo**: é a máquina de desenvolvimento. llama.cpp `b13007` (`llama-server`, build de CPU para Ubuntu), `-c 4096 --jinja`, um pedido por vez.

## 2026-12-05: formato B, conjunto completo (170 casos)

| modelo | idioma | precisão | recall | F0.5 | limpos marcados | p50 ms | p95 ms |
|---|---|---|---|---|---|---|---|
| Qwen3-1.7B Q4_K_M | en | 0.94 | 0.76 | 0.90 | 0/44 | 1326 | 1649 |
| Qwen3-1.7B Q4_K_M | pt-BR | 0.61 | 0.40 | 0.55 | 4/46 | 1570 | 2032 |
| Qwen3-4B-Instruct-2507 Q4_K_M | en | 0.93 | 0.91 | 0.93 | 1/44 | 3572 | 5019 |
| Qwen3-4B-Instruct-2507 Q4_K_M | pt-BR | 0.83 | 0.58 | 0.77 | 1/46 | 5182 | 6852 |

Só os casos com erro (sem limpos nem injeção):

| modelo | idioma | precisão | recall |
|---|---|---|---|
| Qwen3-1.7B Q4_K_M | en | 0.94 | 0.77 |
| Qwen3-1.7B Q4_K_M | pt-BR | 0.71 | 0.41 |
| Qwen3-4B-Instruct-2507 Q4_K_M | en | 0.95 | 0.93 |
| Qwen3-4B-Instruct-2507 Q4_K_M | pt-BR | 0.86 | 0.61 |

Latência por frase (o formato B manda uma frase por chamada; com o cache, só frases novas ou editadas vão ao modelo). A primeira chamada depois de subir o servidor leva mais (processa o prefixo; ~10 s no 1.7B) e não entra nos números acima porque o servidor já tinha atendido uma chamada de aquecimento.

Os alarmes falsos do 4B foram em casos de injeção com `</sentence>` no texto: o modelo "corrigia" a tag escapada. Corrigido depois desta medição: trechos com cara de tag viram marcadores protegidos (`ai/protect.rs`). Ainda não medido de novo.

## 2026-12-05: formato A contra B (Qwen3-1.7B Q4_K_M)

Um terço dos casos (`--every 3`); a execução do formato A foi cortada por tempo em 43 casos. O formato B é o da tabela acima, nos mesmos 43 casos.

| formato | idioma | casos | precisão | recall | limpos marcados | p50 ms | p95 ms |
|---|---|---|---|---|---|---|---|
| A (lista de trechos, `correct/large.md`) | en | 27 | 0.60 | 0.60 | 2/14 | 9916 | 34064 |
| B (frase corrigida + diff) | en | 27 | 0.93 | 0.87 | 0/14 | 1333 | 1667 |
| A | pt-BR | 16 | 0.00 | 0.00 | 8/13 | 9262 | 22008 |
| B | pt-BR | 16 | 0.00 | 0.00 | 1/13 | 1698 | 1985 |

## Decisões

- **Formato de saída: B** para modelos pequenos. Mais preciso, muito menos alarme falso e 6 a 7 vezes mais rápido no 1.7B. O formato A fica para a nuvem e modelos grandes, que também trazem a explicação.
- **Perfil padrão (8 GB de RAM ou mais): Qwen3-4B-Instruct-2507 Q4_K_M.** É o único dos dois que passa em pt-BR (precisão 0.86 nos erros, nenhum limpo marcado).
- **Perfil mínimo: Qwen3-1.7B Q4_K_M**, com ressalva: em pt-BR ele marca 4 de 42 frases limpas e acerta 71% do que marca. O plano trata pt-BR como eliminatório; enquanto não houver um modelo pequeno melhor, o app deve avisar que o perfil mínimo corrige pt-BR pior.
- **Limite de confiança:** não calibrado. Os logprobs ainda não são usados pelo gateway.
- **Pendente:** medir no perfil mínimo de verdade (4 núcleos, 8 GB), uma segunda quantização (Q8_0 do 1.7B), mais de dois modelos, e repetir com 300+ casos.
