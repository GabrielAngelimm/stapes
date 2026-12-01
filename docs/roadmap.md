# Roteiro

Cada fase termina com um critério de pronto verificável. A ordem existe para atacar o maior risco primeiro: se o Stapes não conseguir baixar o volume antes do primeiro som, o produto muda de forma, e é melhor saber disso na primeira semana.

A estimativa em rodadas de agente está em [`estimation.md`](estimation.md).

## Fase 0: protótipo de risco

Um programa de linha de comando (`tools/probe`) que responde cinco perguntas com jogos reais.

| # | Pergunta | Como responder | Pronto quando |
| --- | --- | --- | --- |
| 1 | Dá tempo de baixar o volume antes do primeiro som? | Registrar o instante de `OnSessionCreated`, de `SetMasterVolume` e do primeiro pico captado, em 10 jogos | Volume aplicado antes do primeiro som em pelo menos 9 de 10 jogos |
| 2 | A captura por processo mede antes ou depois do volume da sessão? | Tocar um tom de teste, mudar o volume da sessão e comparar a leitura | Resposta documentada; a fórmula do motor ajustada a ela |
| 3 | Algum anti-cheat reclama? | Jogar partidas com o probe ligado: Rainbow Six Siege (BattlEye), Arc Raiders, Valorant (Vanguard), um jogo com Easy Anti-Cheat | Nenhum aviso, expulsão ou banimento |
| 4 | Funciona com áudio espacial? | Repetir 1 e 2 com Dolby Atmos e Windows Sonic | Volume e medição funcionando, ou limitação documentada |
| 5 | Dá para gravar o volume de um jogo antes da primeira abertura? | Investigar o armazenamento por app do Windows | Viável e seguro, ou descartado com motivo |

Saída: um relatório em `docs/research/fase-0.md` e, se a pergunta 1 falhar, um ADR com o novo caminho.

## Fase 1: motor

Detecta jogos, aplica o volume, mede, salva e restaura. Ainda sem interface; controlado por log.

Pronto quando:

- [x] Um jogo desconhecido abre atrás do escudo cego (−12 dB), em menos de 1 ms. _Teste mudo, 2026-11-29: 0,26 ms._
- [x] Matar o motor no meio de uma partida e abri-lo de novo retoma o jogo aberto. _Teste mudo, 2026-11-29._
- [x] Encerrar o motor normalmente devolve o volume original, mesmo depois de um travamento. _Teste mudo, 2026-11-29: 0,25 → 1,00._
- [x] Um jogo novo é medido e termina no volume certo. _Resident Evil 5, 2026-11-29: escudo em 0,28 ms, medido em −20,1 LUFS, rampa até −0,9 dB; o jogador ouviu o menu num volume normal, sem o estouro de sempre._
- [x] Um jogo conhecido abre já no volume certo, com um jogo de verdade. _For Honor, 2026-11-30: a segunda sessão de áudio do jogo já abriu com o perfil medido, em 0 dB, em 0,30 ms._
- [x] O orçamento de desempenho do motor parado é cumprido. _2026-11-29: 0,000% de CPU e 11,9 MB em 30 s._
- [ ] O orçamento com um jogo protegido e durante a medição é cumprido.

## Fase 2: bandeja

Ícone com os três estados, painel da bandeja e aviso de abertura, ligados ao motor por IPC.

Pronto quando:

- [ ] As telas batem com o design system nos dois temas. _Tema escuro conferido no app nativo em 2026-11-30; falta o claro._
- [ ] O painel abre dentro do orçamento. _2026-11-30: 30 ms aquecido e 98,8 MB com a WebView2, mas a primeira abertura ficou entre 401 e 477 ms, no limite dos 450 ms ([medições](architecture/performance-budget.md#medido))._
- [ ] O aviso aparece quando um jogo abre em janela e não aparece por cima de jogo em tela cheia. _Implementado com o estado de notificação do Windows. No teste com o For Honor a janela do aviso abriu em branco (o build carregava o servidor de desenvolvimento); corrigido. Com o R6 em tela cheia, 2026-12-01, o aviso não apareceu, como deve ser, mas o motor ainda não registrava o motivo. Falta ver o aviso com um jogo em janela e o motivo no log com um em tela cheia._

Também feito nesta fase: ícone com três estados, instância única do motor e da interface, abrir com o Windows, log em arquivo com rotação, troca de saída de áudio sem reiniciar o motor, e aviso no painel quando nenhum jogo da Steam é encontrado.

## Fase 3: janela principal

Biblioteca, detalhe do jogo com gráfico, ajustes e a primeira execução com o som de teste.

Pronto quando: um usuário novo vai da instalação à primeira proteção em menos de 90 segundos sem ajuda.

## Fase 4: comunidade

API em Cloudflare, cliente no motor, download de perfil quando um jogo é instalado e banco populado com os 200 jogos mais jogados.

Pronto quando: um jogo popular instalado pela primeira vez abre protegido, sem passar pelo escudo cego.

## Fase 5: beta com amigos

Instalador assinado, atualização automática e um canal para receber relatos.

Pronto quando: duas semanas de uso por pelo menos 5 pessoas sem nenhum volume preso nem travamento do motor.

## Fase 6: Steam

Steamworks, página da loja, trailer e lançamento.

Pronto quando: o app é aprovado pela Valve e instala e atualiza pela Steam.
