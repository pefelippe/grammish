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

Latência por caso (o formato B manda uma frase por chamada, e quase todos os casos têm uma frase só; com o cache, só frases novas ou editadas vão ao modelo). Não houve chamada de aquecimento: o servidor subiu, respondeu ao `/health` e o eval começou, então a primeira chamada de cada idioma, que processa o prefixo, entra nos números. Num teste à parte com o 1.7B, um texto de duas frases logo depois de subir o servidor levou cerca de 10 s (duas chamadas).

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
- **Perfil padrão (12 GB de RAM ou mais): Qwen3-4B-Instruct-2507 Q4_K_M.** É o único dos dois que passa em pt-BR (precisão 0.86 nos erros, nenhum limpo marcado). O limite de 12 GB é uma escolha (o 4B Q4_K_M ocupa 2,5 GB mais o contexto, ao lado do resto do sistema), não uma medição: nada foi medido numa máquina de 8 GB.
- **Perfil mínimo (menos de 12 GB): Qwen3-1.7B Q4_K_M**, com ressalva: em pt-BR ele marca 4 de 42 frases limpas e acerta 71% do que marca. O plano trata pt-BR como eliminatório; enquanto não houver um modelo pequeno melhor, o app deve avisar que o perfil mínimo corrige pt-BR pior.
- **Limite de confiança:** não calibrado. Os logprobs ainda não são usados pelo gateway.
- **CI (`eval.yml`):** metade dos casos de cada idioma (`--every 2`) no 1.7B. Medido aqui nesse subconjunto: en precisão 0.95 (piso no CI: 0.85), pt-BR 0.60 (relatado, sem piso).
- **Pendente:** medir no perfil mínimo de verdade (4 núcleos, 8 GB), uma segunda quantização (Q8_0 do 1.7B), mais de dois modelos, e repetir com 300+ casos.
