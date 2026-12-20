# Roteiro

Cada fase termina com um critério de pronto verificável. A ordem existe para atacar o maior risco primeiro: se o Stapes não conseguir baixar o volume antes do primeiro som, o produto muda de forma, e é melhor saber disso na primeira semana.

A estimativa em rodadas de agente está em [`estimation.md`](estimation.md).

## Próximos passos

Decidido em 2026-12-02: antes de qualquer versão para amigos, o app é refinado até ficar excepcional. As etapas são feitas nesta ordem, e cada uma só termina com o OK de quem usa.

### Etapa 1: jogos de verdade (≈ 6 rodadas, mais 1 a 2 h de jogo)

- [ ] Reiniciar o PC: o motor volta sozinho, o ícone aparece e o primeiro jogo já abre protegido. _2026-12-03: o motor voltou 34 s depois de o Windows ligar, esperou a saída de áudio ficar pronta e o ícone apareceu. Falta ver o primeiro jogo._
- [ ] Rainbow Six Siege e For Honor: medir de novo, com o progresso aparecendo, e abrir a segunda vez já no volume certo. _2026-12-03: o For Honor abriu a −12 dB em 0,9 ms, e o chat de voz dele em 0,3 ms. O chat se pôs a 100% sozinho, e o jogo fica mudo fora de foco: os dois casos foram corrigidos ([ADR 0011](adr/0011-quem-mexeu-no-volume.md)). Falta ouvi-lo tocar._
- [ ] Três jogos que nunca abriram com o Stapes. Com eles, o placar da fase 0 vai a 6 de 10. _2026-12-03: o primeiro foi o Unravel Two, protegido em 0,3 ms, medido em 38 s e já no volume certo na segunda abertura. Faltam dois._
- [ ] Um jogo em janela mostra o aviso de abertura; um em tela cheia, não. _2026-12-03: o Resident Evil 5 e o Unravel Two em tela cheia não mostraram. Na primeira abertura do Unravel Two, que o Windows não viu como tela cheia, o motor mandou mostrar. Falta alguém confirmar que viu._
- [ ] Trocar a saída de áudio (fone e caixa) com o jogo aberto.
- [ ] Mexer no controle do jogo no mixer do Windows e na página de som das Configurações, e conferir que o volume volta ao sair.
- [x] CPU e memória com um jogo protegido, durante a medição e com o medidor na tela. _2026-12-03: [o motor fica dentro do orçamento de CPU](architecture/performance-budget.md#medido). A memória da interface segue na etapa 4._
- [ ] Pergunta 2 da fase 0, observando a saída do escudo num jogo real, sem som de teste.

### Etapa 2: refinamento visual (≈ 10 rodadas)

- [ ] A lista de ajustes de quem usa, que vem primeiro.
- [x] Volume em um número de 0 a 100, em vez de LUFS e dB, e uma regra só no lugar dos dois modos ([ADR 0012](adr/0012-uma-regra-e-um-numero.md)). _2026-12-03: pedido de quem usa, que não entendia a referência nem os números negativos. Aprovado por ele._
- [x] Uma exceção por jogo, com confirmação, no lugar de "Usar como meu volume" e "Deixar como está". _2026-12-04: pedido de quem usa. Falta ele usar com um jogo de verdade._
- [x] Leve, Médio e Forte explicados com um exemplo desenhado, e espaçamentos, colunas e cartões iguais em todas as telas. _2026-12-04: conferido nos dois temas e em três tamanhos de janela. Falta o OK de quem usa._
- [x] Ajustes sem poluição, com a proteção e o tema bem diferentes um do outro, e uma revisão geral das telas. _2026-12-04: a proteção virou um som só e o tema, o símbolo em três luzes. As ações de um jogo são uma lista única, as listas terminam na margem da página e a linha escolhida é neutra, porque amarelo é o que o Stapes tira. Falta o OK de quem usa._
- [x] Botões com a cara do Stapes, os de uma mesa de som: o que se aperta é uma tecla, o que desliza é uma capa de fader, o que informa são luzes. _2026-12-20: "Nunca baixar" e "Medir de novo" ficaram iguais, os dois com confirmação, e o volume de um jogo também se arrasta. Falta o OK de quem usa._
- [x] A capa clicada voa até o detalhe, enquanto a gaveta entra pela direita e as colunas da página saem do caminho junto com ela. _2026-12-20: pedido de quem usa. Fechar faz o caminho de volta. Com a gaveta aberta, trocar de jogo só a dissolve: quem usa achou o voo demais ali._
- [x] "Desligar a proteção", "Ligar a proteção" e "Medir de novo": cada tecla com o próprio desenho e o que ela faz embaixo do nome, e as três perguntam antes. _2026-12-20: pedido de quem usa, que achou "Nunca baixar" confuso._
- [x] Ajustes que respondem no clique: os interruptores não esperam o motor gravar, o tema troca num esmaecer curto, e a proteção na primeira vez só move o que mudou. _2026-12-20: pedido de quem usa._
- [x] No detalhe de um jogo, o título, o número entre as teclas − e + e a explicação ficam no mesmo eixo da arte. _2026-12-20: pedido de quem usa, escolhido entre quatro versões lado a lado. Falta o OK dele._
- [x] No limite do volume de um jogo, a explicação embaixo do medidor diz por que não vai além: com o mouse na tecla apagada, puxando a alavanca ou pelo teclado. No painel da bandeja, é a linha embaixo do nome. _2026-12-20: pedido de quem usa. Nada novo aparece na tela e nada muda de tamanho._
- [x] "Não é um jogo" e "Detalhes" são duas teclas iguais na borda de baixo, com desenho, peso e movimento da mesma família das outras ações. _2026-12-20: pedido de quem usa, escolhido entre quatro versões._
- [x] Biblioteca que se entende de relance: um desenho e duas linhas para o estado (o que acontece e o que isso muda), "47, era 87" no volume e a linha do "Seu volume" descendo por todos os jogos. As telas dizem o mesmo com as mesmas palavras. _2026-12-20: pedido de quem usa, escolhido entre três versões._
- [x] A arte do jogo aparece inteira e acaba numa divisão limpa. A luz dela começa ali, atrás do título, que fica no meio do espaço até o cartão, e some no fundo. _2026-12-20: pedido de quem usa, depois de ver a arte derretendo no título. Os títulos ficam legíveis sobre as 12 capas de exemplo, nos dois temas (contraste de 5,3 para cima)._
- [x] "Não é um jogo", para programas da Steam, e o volume de um jogo de 5 em 5 nas teclas e de 1 em 1 ao arrastar. _2026-12-20: pedidos de quem usa, que quer tirar o DSX da biblioteca. Falta ele usar._
- [x] A proteção na primeira vez contada no tempo, com um escudo para cada força, no lugar da onda. _2026-12-20: pedido de quem usa, aprovado por ele._
- [x] Capas dos jogos também no painel e no aviso, como na biblioteca. _2026-12-03: as da Steam deste PC, conferidas no app; o detalhe do jogo ganhou a arte larga._
- [x] Cabeçalhos da biblioteca alinhados com as colunas, e o "ref." da escala embaixo do entalhe do medidor. _2026-12-03._
- [x] "Primeira vez · escudo cego" quebra em duas linhas no painel. O texto também é jargão. _2026-12-03: virou "Começa baixo até ser medido"._
- [x] Um jogo sem medição mostra −12,0 dB nos recentes e um traço na biblioteca: escolher um só. _2026-12-03: traço nos dois; o motor manda o ganho só do que conhece._
- [x] O progresso da medição desenhado, não só escrito. _2026-12-03: um traço para cada segundo ouvido. Falta vê-lo andar com um jogo de verdade (etapa 1)._
- [ ] Movimento: abertura do painel, troca de seção, entrada do aviso. Só onde ajuda a entender. _2026-12-03: feito, e desligado para quem pede menos movimento no Windows. Falta o OK de quem usa._
- [x] Tema claro conferido em todas as telas. _2026-12-03: 16 situações no navegador; painel, biblioteca, detalhe e aviso também no app._
- [ ] Primeira abertura do painel com folga nos 450 ms. _2026-12-03: 434 a 464 ms em 5 de 6 aberturas, ainda no limite._
- [ ] Design system publicado com o que mudou (medidor, progresso, capas, controle segmentado), depois da lista de quem usa.
- [ ] Revisão final com capturas de todas as telas, nos dois temas, contra o design system.

### Etapa 3: o que falta da fase 3 (≈ 27 rodadas)

- [ ] Primeira execução (3.5), que leva o jogador a "Seu volume".
- [ ] A cena de "Seu volume" (3.6) ouvida e aprovada por quem usa. _2026-12-03: a primeira versão existe, toda gerada. Trocá-la por gravações de verdade, com voz, é uma opção._
- [ ] Histórico de volume e gráfico do detalhe (3.7).
- [ ] Notar sozinho quando o jogador mudou o volume dentro do jogo, ouvindo alguns segundos de cada abertura (3.8).
- [ ] Botão de pausar. As mensagens já existem no contrato; faltam o motor e a tela.
- [ ] Atalhos globais (parte da 3.4).
- [ ] Teclado, leitor de tela e estados vazios (3.9).

### Etapa 4: robustez (≈ 8 rodadas)

- [x] Um jogo que muda o próprio volume no mixer ao abrir não pode furar o escudo ([ADR 0011](adr/0011-quem-mexeu-no-volume.md)). _2026-12-03: o For Honor faz isso. No teste mudo, o escudo voltou em 0,24 ms, e o controle do jogador continuou valendo. Falta repetir com o For Honor._
- [x] Uma medição nunca desiste, e a tela diz quando está esperando o jogo tocar. _2026-12-03._
- [ ] O medidor para com a janela principal minimizada.
- [ ] Memória da interface com a janela principal aberta dentro dos 120 MB ([medido: 155,6 MB parada e até 221 MB com o medidor ao vivo](architecture/performance-budget.md#medido)).
- [ ] O motor aparece como "Stapes", com o ícone, no mixer do Windows e no Gerenciador de Tarefas. Hoje é "stapes-engine", e só aparece no mixer enquanto ouve um jogo.
- [ ] O teste mudo de ponta a ponta vira ferramenta do repositório, para rodar antes de cada versão.
- [ ] Dois dias de uso normal sem nada estranho no log.

Com as quatro prontas, sai a primeira versão marcada no GitHub (`v0.9.0`), e seguem o beta com amigos (fase 5), o banco da comunidade (fase 4) e a Steam (fase 6). Enquanto a etapa 3 anda, vale começar o que depende de terceiros: a verificação de identidade para assinar o instalador e a conta de desenvolvedor da Steam, que levam dias.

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
- [x] Fechar o jogo devolve o volume do jogador, e uma mudança dele no mixer é respeitada. _Teste mudo, 2026-12-02, 10 de 10 verificações ([ADR 0010](adr/0010-devolver-o-volume-ao-fechar.md))._
- [x] Um jogo novo é medido e termina no volume certo. _Resident Evil 5, 2026-11-29: escudo em 0,28 ms, medido em −20,1 LUFS, rampa até −0,9 dB; o jogador ouviu o menu num volume normal, sem o estouro de sempre._
- [x] Um jogo conhecido abre já no volume certo, com um jogo de verdade. _For Honor, 2026-11-30: a segunda sessão de áudio do jogo já abriu com o perfil medido, em 0 dB, em 0,30 ms._
- [x] O orçamento de desempenho do motor parado é cumprido. _2026-11-29: 0,000% de CPU e 11,9 MB em 30 s._
- [ ] O orçamento com um jogo protegido e durante a medição é cumprido.

## Fase 2: bandeja

Ícone com os três estados, painel da bandeja e aviso de abertura, ligados ao motor por IPC.

Pronto quando:

- [x] As telas batem com o design system nos dois temas. _Conferidas no app em 2026-11-30 (escuro) e 2026-12-03 (os dois, depois do refinamento)._
- [ ] O painel abre dentro do orçamento. _2026-11-30: 30 ms aquecido e 98,8 MB com a WebView2, mas a primeira abertura ficou entre 401 e 477 ms, no limite dos 450 ms ([medições](architecture/performance-budget.md#medido))._
- [ ] O aviso aparece quando um jogo abre em janela e não aparece por cima de jogo em tela cheia. _Implementado com o estado de notificação do Windows. No teste com o For Honor a janela do aviso abriu em branco (o build carregava o servidor de desenvolvimento); corrigido. Com o R6 em tela cheia, 2026-12-01, o aviso não apareceu, como deve ser, mas o motor ainda não registrava o motivo. Falta ver o aviso com um jogo em janela e o motivo no log com um em tela cheia._

Também feito nesta fase: ícone com três estados, instância única do motor e da interface, abrir com o Windows, log em arquivo com rotação, troca de saída de áudio sem reiniciar o motor, e aviso no painel quando nenhum jogo da Steam é encontrado.

## Fase 3: janela principal

Biblioteca, detalhe do jogo com gráfico, ajustes e a primeira execução com o som de teste. As telas foram aprovadas em 2026-12-01 ([quadro de design](https://claude.ai/artifact/69dQiQB9MXL52kYUwieQQG)).

Decisões de produto, 2026-12-01:

- **O Stapes só abaixa.** O ganho vale em cima do volume que o jogador deixou no mixer do Windows e nunca passa dele.
- **Uma regra e um número** (2026-12-03). Um jogo mais alto que "Seu volume" é baixado até ele, e um mais baixo fica como está. Substitui os modos "Contra susto" e "Nivelar todos" ([ADR 0012](adr/0012-uma-regra-e-um-numero.md)).

| # | Módulo | Rodadas | Estado |
| --- | --- | --- | --- |
| 3.1 | Janela principal: criada sob demanda, barra de título própria, navegação, tema | 4 | Feito |
| 3.2 | Biblioteca: jogos da Steam pelo IPC, estados, filtros, busca, capas da biblioteca Steam | 5 | Feito |
| 3.3 | Detalhe do jogo: volume só dele, desligar a proteção e medir de novo (com confirmação) | 3 | Feito |
| 3.4 | "Seu volume" e Ajustes: proteção na primeira vez, aviso, iniciar com o Windows, tema, atalhos globais | 7 | Feito, menos os atalhos globais |
| 3.5 | Primeira execução: os quatro passos e o destaque do ícone na bandeja | 3 | |
| 3.6 | A cena para escolher "Seu volume", entrando do silêncio e seguindo o controle | 5 | Feito, falta alguém ouvir |
| 3.7 | Histórico de volume e o gráfico do detalhe | 6 | |
| 3.8 | Notar quando o volume mudou dentro do jogo: medição leve a cada abertura | 6 | |
| 3.9 | Estados vazios, tema claro, teclado e leitor de tela, revisão com capturas de tela | 3 | |

A cena (3.6) só toca quando o jogador clica. O gráfico (3.7) mostra a medição e as mudanças de volume: depois da medição o motor não ouve o jogo, para ficar leve.

Pronto quando:

- [ ] Um usuário novo vai da instalação à primeira proteção em menos de 90 segundos sem ajuda.
- [ ] As telas batem com o quadro de design nos dois temas.
- [ ] A janela principal fecha por inteiro quando o jogador a fecha, e o motor segue no orçamento.

## Fase 4: comunidade

API em Cloudflare, cliente no motor, download de perfil quando um jogo é instalado e banco populado com os 200 jogos mais jogados.

Pronto quando: um jogo popular instalado pela primeira vez abre protegido, sem passar pelo escudo cego.

## Fase 5: beta com amigos

Instalador assinado, atualização automática e um canal para receber relatos. O desinstalador devolve o volume de qualquer jogo que tenha ficado para trás ([ADR 0010](adr/0010-devolver-o-volume-ao-fechar.md)), e uma interface de versão diferente da do motor, no meio de uma atualização, fecha e reabre na nova em vez de ficar sem estado.

Pronto quando: duas semanas de uso por pelo menos 5 pessoas sem nenhum volume preso nem travamento do motor.

## Fase 6: Steam

Steamworks, página da loja, trailer e lançamento.

Pronto quando: o app é aprovado pela Valve e instala e atualiza pela Steam.
