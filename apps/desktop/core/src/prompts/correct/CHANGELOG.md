# correct: changelog

## 0.1.0 (2026-12-05)

- Primeira versão da variante `small-en`: instruções curtas (8 regras) e 9 exemplos.
- Exemplos cobrem: erros múltiplos, palavras confundidas, texto correto, gíria em chat, marcadores ⟦n⟧, tentativa de injeção, frase com contexto, grafia britânica, artigo e preposição.
- Regras que saíram do prompt por serem garantidas no código: trechos protegidos (marcadores), palavra ainda sendo digitada, pontuação final em chat, limite e ordem de sugestões, outro idioma.
- Efeito medido no eval: ainda não medido (o eval é da fase 2).

## 0.2.0

- Variante `small-pt-BR`: `small.pt-BR.md` e `examples.pt-BR.jsonl` (acentos, crase, concordância, regência, texto limpo, injeção, marcadores).
- `large.md`: o check da API Go (formato A), movido para cá para o motor da nuvem.
- Efeito medido: ainda não (o eval da fase 2 mede a partir desta versão).
