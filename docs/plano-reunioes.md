# Plano: anotações e legendas de reuniões

Objetivo: o Grammish percebe que uma chamada começou (Zoom, Meet, Teams e outros) e, sem servidor, faz duas coisas:

- mostra legendas ao vivo numa janela própria;
- ao final, salva anotações em bullets no Obsidian, em `Meeting Notes/<dia>/<hora> - <título>.md`.

Tudo roda no computador, como o resto do app.

## Decisões tomadas

| Tema | Decisão |
|---|---|
| Captura | Dois fluxos no Windows (WASAPI): o loopback do sistema traz as outras pessoas e o microfone traz você. Funciona com qualquer app de chamada e não depende de legendas nem de APIs do Zoom ou do Meet. |
| Quem falou | Só "Você" e "Outros", tirados dos dois fluxos. Separar cada participante (diarização) fica fora. |
| Transcrição | Local, com whisper.cpp (`whisper-server`) como sidecar, no mesmo esquema do `llama-server`: script de fetch com checksum, porta e chave aleatórias, Job Object e download do modelo com SHA-256. Só modelos multilíngues, porque o pt-BR é obrigatório. |
| Legendas | O mais rápido possível. A legenda é provisória e vai sendo corrigida: a cada 300 a 500 ms o whisper retranscreve a fala em andamento e a linha atual é reescrita, e quando a pausa fecha a frase a linha fica fixa. Para isso ficar rápido, as legendas e as anotações usam modelos diferentes: as legendas usam um modelo pequeno, que fica sempre carregado durante a chamada, e o whisper usa a placa de vídeo pelo Vulkan quando houver uma (o build Vulkan funciona com placas NVIDIA, AMD e Intel). As anotações retranscrevem os trechos fechados com um modelo maior, que ninguém está esperando. A janela é a mesma base do `overlay.rs`: sempre no topo, deixa o clique passar e pode ser movida e escondida. |
| Início | Automático em toda chamada detectada. Um indicador fica visível enquanto grava, e a bandeja, o Ctrl+Alt+G e o "desligar por app" também param a gravação. |
| Anotações | Uma tarefa nova no gateway, `notes`, com pacote de prompt próprio: resumo em bullets, decisões e tarefas (com o responsável, quando foi dito). A transcrição é dado e nunca é instrução. Vale o modelo local ou a sua chave (BYOK). |
| Arquivos | Uma pasta por dia e um arquivo por reunião: `Meeting Notes/2026-12-08/1430 - Título.md`, com frontmatter (data, app, duração). O cofre vem do `%APPDATA%\obsidian\obsidian.json` (lista os cofres) ou é escolhido nas configurações. A pasta é configurável e o padrão é "Meeting Notes". |
| O que fica | Só as anotações. Durante a reunião a transcrição fica num arquivo temporário na pasta de dados do app, para sobreviver a um crash, e é apagada quando a nota é escrita. O áudio nunca vai para o disco. |
| Plataformas | Windows primeiro. No macOS o áudio do sistema exige ScreenCaptureKit, que é um projeto à parte e fica para uma fase posterior. |

## Riscos e o que medir

- **Atraso das legendas.** A meta é a primeira palavra aparecer em até 1 s com placa de vídeo e em até 1,5 s só com o processador, e ser medida já na fase 2, como o eval mede o modelo de texto. Se o whisper só no processador não chegar lá, os candidatos para as legendas são modelos feitos para transcrever ao vivo, como o sherpa-onnx com modelos streaming e o Parakeet. Antes de trocar, a qualidade deles em pt-BR precisa ser medida.
- **RAM.** O Qwen3 4B ocupa 2.5 GB e o whisper `small` cerca de 0.9 GB. Com menos de 12 GB, o `llama-server` fica descarregado durante a chamada e o resumo roda depois que o whisper sai da memória.
- **Reuniões longas.** Uma hora de fala passa do que o Qwen pequeno resume bem. O resumo é feito por partes de cerca de 10 minutos e depois as partes são juntadas.
- **Detecção.** Tem que ser verificada no Windows real. As pistas são:
  - quais apps estão usando o microfone (`CapabilityAccessManager\ConsentStore\microphone` no registro mostra o uso por app, inclusive o do navegador);
  - os processos do Zoom e do Teams;
  - o título da janela do navegador para o Meet ("Meet - ...").

  A reunião termina quando o app para de usar o microfone por mais de 60 s.
- **Consentimento.** Gravar começa sem pergunta. Em vários lugares todos os participantes precisam concordar. Ao ligar o recurso, o app mostra um aviso uma vez. Durante a gravação, um indicador fica sempre visível e o botão de parar fica a um clique.

## Fases

| Fase | Entrega |
|---|---|
| 1 | Captura WASAPI (loopback e microfone), VAD e reamostragem para 16 kHz mono. Comando de teste que grava 30 s e mostra os trechos. |
| 2 | Sidecar `whisper-server`: fetch, catálogo, download, perfil por RAM e descarga por ociosidade. Testes no `grammish-core` como os do `llama-server`. |
| 3 | Legendas ao vivo: janela de overlay, "Você" e "Outros", início e parada manual pela bandeja. |
| 4 | Detecção de chamada e início e fim automáticos, indicador, aviso de consentimento, bandeja e Ctrl+Alt+G. |
| 5 | Tarefa `notes` no gateway (pacote de prompt, resumo por partes, eval com transcrições sintéticas em en e pt-BR). |
| 6 | Escritor do Obsidian: escolha do cofre, pasta do dia, nome do arquivo sem colisão, frontmatter e limpeza da transcrição temporária. Tela de configurações. |
| 7 | macOS: ScreenCaptureKit, microfone e permissões. |
| 8 | Sugestão de resposta: quando alguém pergunta algo a você ("vocês sabem se o Salesforce tem isso?"), o app pesquisa e mostra um rascunho de resposta curto ao lado das legendas. Veja abaixo. |

## Sugestão de resposta

- **Quando:** a pergunta é detectada no fluxo "Outros" (frase interrogativa, dirigida a você ou ao grupo). Também há um atalho para pedir na hora. Para não incomodar, a sugestão aparece pequena e some sozinha se você não olhar.
- **Contexto:** os últimos 2 a 3 minutos da transcrição, a pergunta e, se você quiser, notas suas (sobre o produto, os clientes etc.).
- **Pesquisa:** precisa de internet. O modelo local responde só com o contexto. Para pesquisar na web, a sua chave de nuvem (por exemplo, a ferramenta de busca do Claude) é usada. Isso é opcional e fica desligado por padrão, porque manda o trecho da conversa para fora do computador.
- **Resposta:** duas ou três frases que você pode falar, com as fontes logo abaixo, para conferir antes.
- **O que já serve:** a captura, as legendas, o "Você" e "Outros" e o gateway das fases 1 a 5. A fase 8 acrescenta a detecção de perguntas, a tarefa `answer` no gateway e a busca.

## Estado da implementação (2026-12-08, branch `feat/meeting-notes`)

Medido aqui no WSL (6 núcleos, só processador): o `whisper-server` real transcreve 11 s de fala em 0,6 a 1 s com o `base` e em 2,4 a 3 s com o `small`. Com o áudio tocado em tempo real pela sessão, a primeira legenda provisória aparece cerca de 1 s depois do começo da fala, e a linha é reescrita até a frase fechar (teste `live_captions_from_a_real_server`). As anotações rodaram no Qwen3 4B de verdade (teste `notes_with_a_real_model`), com uma reunião sintética em pt-BR de 50 falas, cerca de 5 minutos de conversa (1904 tokens de entrada e 659 de saída, uma parte só). Elas saíram boas: o título, 7 bullets e 5 decisões com os números certos, e 6 tarefas. Duas tarefas saíram com o responsável errado ou repetidas. A parte levou 5,6 minutos aqui, com 2 threads. Numa máquina com mais núcleos deve ficar perto de 2 minutos, mas isso ainda não foi medido. Por isso cada chamada de anotações tem prazo de 10 minutos, e não os 90 s do rewrite. Nada foi testado no Windows real: a captura, a detecção, a janela de legendas e a escrita no cofre foram só compiladas para `x86_64-pc-windows-msvc`, numa cópia do app sem o plugin de atualização (o `ring` precisa de compilador C, que o WSL não tem).

| Fase | Feito | Não feito |
|---|---|---|
| 1 | Captura com o `cpal` (microfone e loopback WASAPI), reamostragem para 16 kHz mono, VAD por volume com piso de ruído adaptativo, com testes | Comando de teste que grava 30 s |
| 2 | `scripts/fetch-whisper.sh` (b5907, checksum; no macOS compila do código-fonte), catálogo com `base` e `small` (SHA-256), download com progresso, sidecar com porta aleatória, reinício e Job Object, descarregado no fim da reunião | Perfil por RAM e GPU: os dois modelos são sempre os mesmos e rodam no processador |
| 3 | Sessão no `grammish-core`: legendas provisórias a cada 400 ms (a mais nova substitui a antiga), finais primeiro, "Você" e "Outros", eco do alto-falante descartado, ruído que o whisper vira texto descartado; janela de legendas | — |
| 4 | Detecção pelo registro (apps usando o microfone) e pelo título da aba no navegador, início depois de duas leituras, fim depois de 60 s sem microfone, indicador na janela e na bandeja, aviso de consentimento nas configurações, bandeja, Ctrl+Alt+G e "desligar por app" | Testar no Windows real com Zoom, Teams e Meet |
| 5 | Pacotes `notes` e `notes_merge`, resumo por partes de cerca de 1800 tokens, juntadas de 4 em 4, com testes | Eval com transcrições sintéticas |
| 6 | Cofre do `obsidian.json` ou escolhido, pasta do dia, nome sem colisão, frontmatter, transcrição temporária apagada, nota de reunião interrompida escrita depois, seção nas configurações e linha no painel | — |
| 7 | — | macOS: só o microfone é capturado e não há detecção. Falta ScreenCaptureKit |
| 8 | Pergunta detectada nas falas dos outros, botão "Sugerir resposta" na janela, pacote `answer`, busca na web com a ferramenta do Claude e fontes | Busca com OpenAI e Gemini: esses provedores respondem só com o contexto |

Divergências deste plano:

- **GPU:** o whisper.cpp não publica um build Vulkan para Windows, e o build CUDA tem 700 MB. Por isso o app usa o build para processador. A meta de 1,5 s só com o processador foi atingida aqui.
- **Modelo das anotações:** é o `small`, rodando ao mesmo tempo que o `base` com 2 threads. Se ele atrasa mais de 12 frases, essas frases ficam com o texto das legendas.
- **Janela de legendas:** ela não deixa o clique passar, porque precisa dos botões (parar, sugerir resposta, esconder). Ela pode ser arrastada pela barra e encolhe para só a barra quando as legendas e as respostas estão desligadas.
- **Atalho para pedir resposta:** é um botão na janela de legendas, não um atalho de teclado.
- **Reunião sem fala:** não gera nota.
- **RAM:** o `llama-server` não é descarregado durante a chamada. Com pouca RAM, o modelo de texto e os dois do whisper ficam carregados juntos. Isso ainda não foi feito.
- **Modo só ortografia:** sem modelo de texto, a nota não é escrita. A transcrição temporária fica guardada e é tentada de novo a cada 5 minutos, até haver um modelo.
- **Tempo das anotações:** uma hora de conversa dá cerca de 10 partes, mais as junções. Neste WSL, com 2 threads, isso levaria mais de uma hora no modelo local. Com uma chave de nuvem é uma chamada só, de segundos. O próximo passo é medir num PC Windows comum e, se precisar, usar partes maiores ou saídas menores.
