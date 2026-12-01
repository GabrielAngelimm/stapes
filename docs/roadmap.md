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

Biblioteca, detalhe do jogo com gráfico, ajustes e a primeira execução com o som de teste. As telas foram aprovadas em 2026-12-01 ([quadro de design](https://claude.ai/artifact/69dQiQB9MXL52kYUwieQQG)).

Decisões de produto, 2026-12-01:

- **O Stapes só abaixa.** O ganho vale em cima do volume que o jogador deixou no mixer do Windows e nunca passa dele.
- **Dois modos.** "Contra susto" é o padrão: baixa só os jogos que abrem bem acima da referência, e um jogo que o jogador já ajustou fica como está. "Nivelar todos" é opcional: mantém todos os jogos perto da referência e segue medindo durante a partida.
- **"Bem acima" são 4 dB** (2026-12-01). No "Contra susto", um jogo até 4 dB acima da referência fica como está; um jogo mais alto é baixado até 4 dB acima dela, nunca mais. O Rainbow Six Siege do jeito que o jogador deixou (−17,5 LUFS com referência de −21) não é cortado. A margem é uma constante do núcleo (`Mode::JUMP_SCARE_MARGIN`) e pode virar ajuste se os testes pedirem.

| # | Módulo | Rodadas |
| --- | --- | --- |
| 3.1 | Janela principal: criada sob demanda, barra de título própria, navegação, tema | 4 |
| 3.2 | Biblioteca: jogos da Steam pelo IPC, estados, filtros, busca, capas da biblioteca Steam | 5 |
| 3.3 | Detalhe do jogo: fatos, ajuste fino sob o teto, medir de novo, "não é um jogo" | 3 |
| 3.4 | Ajustes: os dois modos, referência, volume da primeira abertura, aviso, iniciar com o Windows, tema, atalhos globais | 7 |
| 3.5 | Primeira execução: os quatro passos e o destaque do ícone na bandeja | 3 |
| 3.6 | Som de teste: ruído rosa na referência, entrando baixo e subindo aos poucos | 5 |
| 3.7 | Histórico de volume e o gráfico do detalhe | 6 |
| 3.8 | Modo "Nivelar todos": medição leve durante a partida e ajuste lento | 6 |
| 3.9 | Estados vazios, tema claro, teclado e leitor de tela, revisão com capturas de tela | 3 |

O som de teste (3.6) só é ouvido com o OK explícito do jogador. O gráfico (3.7) depende de uma decisão: no modo "Contra susto" o motor não ouve o jogo depois da medição, para ficar leve, então o gráfico mostra a medição e as mudanças de ganho; a curva da partida inteira existe no modo "Nivelar todos".

Pronto quando:

- [ ] Um usuário novo vai da instalação à primeira proteção em menos de 90 segundos sem ajuda.
- [ ] As telas batem com o quadro de design nos dois temas.
- [ ] A janela principal fecha por inteiro quando o jogador a fecha, e o motor segue no orçamento.

## Fase 4: comunidade

API em Cloudflare, cliente no motor, download de perfil quando um jogo é instalado e banco populado com os 200 jogos mais jogados.

Pronto quando: um jogo popular instalado pela primeira vez abre protegido, sem passar pelo escudo cego.

## Fase 5: beta com amigos

Instalador assinado, atualização automática e um canal para receber relatos.

Pronto quando: duas semanas de uso por pelo menos 5 pessoas sem nenhum volume preso nem travamento do motor.

## Fase 6: Steam

Steamworks, página da loja, trailer e lançamento.

Pronto quando: o app é aprovado pela Valve e instala e atualiza pela Steam.
