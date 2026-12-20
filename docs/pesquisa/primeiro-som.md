# Dá tempo de baixar o volume antes do primeiro som?

O Stapes só existe se a resposta for sim. Antes do app, um protótipo de linha de comando respondeu com sons sintéticos e com jogos de verdade, entre novembro e dezembro de 2026.

**Sim.** O volume fica pronto em menos de 1 ms, e um jogo leva de alguns milissegundos a vários segundos até tocar.

## Como foi medido

O protótipo aplicava −20 dB em toda sessão de áudio nova, no instante em que o Windows avisava dela (`OnSessionCreated`), e lia o medidor de pico da sessão a cada 1 ms até o primeiro som. O medidor vê o áudio quando o Windows o processa, antes de ele chegar ao fone, então o som que se ouve vem ainda depois.

## O pior caso

Um programa que toca no mesmo instante em que abre o áudio. São três processos novos, cada um tocando um som do Windows logo ao abrir:

| Volume aplicado | Primeiro som |
| --- | --- |
| 0,28 ms | 14,0 ms |
| 0,26 ms | 12,7 ms |
| 0,25 ms | 7,9 ms |

Aplicar o volume inclui descobrir qual executável abriu a sessão. Mesmo aqui, o som veio de 30 a 50 vezes depois.

## Jogos

| Jogo | Volume aplicado | O que mais se viu |
| --- | --- | --- |
| Rainbow Six Siege | 0,39 ms | Primeiro som 20,6 s depois. BattlEye não reclamou |
| Resident Evil 5 | 0,28 ms | Medido em −20,1 LUFS, no menu |
| For Honor | 0,85 ms | Abre uma segunda sessão, a do chat de voz, e a põe a 100% sozinho |
| Unravel Two | 0,30 ms | Medido em −32,0 LUFS, mais baixo que a maioria. Ficou como estava |

## O que isso ensinou

- **Os jogos abrem o áudio muito antes de tocar.** A folga de verdade é de segundos. O caso sintético é o pior mesmo.
- **Nem todo áudio novo é de um jogo.** Um `svchost.exe` e os ajudantes do Discord também abriram sessões durante a partida. O motor só age sobre o que reconhece como jogo, em vez de agir sobre tudo menos uma lista.
- **O volume fica preso.** O Windows guarda o último volume de cada programa. Se o jogo fecha antes de o volume voltar, a próxima abertura já vem baixa, com ou sem o Stapes. Daí o diário de volumes ([0005](../adr/0005-banco-local-e-diario.md), [0010](../adr/0010-devolver-o-volume-ao-fechar.md)).
- **A pasta não basta para reconhecer um jogo.** O Rainbow Six copia o executável para fora da Steam antes de rodar. O catálogo também reconhece o nome do executável, quando um jogo só tem esse nome.
- **Os primeiros segundos podem ser silêncio.** Medido na tela de carregamento, o Rainbow Six deu −50,5 LUFS. Agora só conta o que soa acima de −45 LUFS, e a medição espera o tempo que for.

## A captura ouve o jogo antes ou depois do mixer?

Para medir, o motor captura só o som do processo do jogo. A documentação do Windows não diz se esse som vem antes ou depois do volume do jogo no mixer. Faz diferença: enquanto mede, o jogo está 12 dB mais baixo.

**Depois.** Um programa tocou um tom com pico de 0,001, e outro o capturou. Deu o mesmo no Windows Server 2022 e no 2025, que têm o áudio do Windows 10 e o do 11:

| Volume no mixer | Pico capturado |
| --- | --- |
| 1% | 0,00001 |
| 2% | 0,00002 |
| 4% | 0,00004 |

Então o motor soma de volta o que tirou, e chega ao volume em que o jogo toca de verdade.

O teste mostrou mais uma coisa. **Quem captura também é uma sessão no mixer**, com o próprio controle, e ele também baixa o que se ouve. Um jogador que abaixasse o Stapes faria o motor medir todo jogo como mais baixo do que é, e depois deixá-lo tocar alto demais.

A captura não aceita ficar escondida nem entrega esse controle. Então o motor prepara a sessão dele antes de ouvir, pelo gerenciador de sessões do Windows: fora do mixer, e sempre em volume máximo.

## Quanto do som a captura guarda?

Quase nada. O motor pedia ao Windows 200 ms de som e o buscava 15 vezes por segundo. Mas, para um programa, o Windows guarda só os últimos 30 ms, em pedaços de 10 ms, e joga fora o que não foi buscado a tempo. Uma medição de 20 s levava uns 45 s de jogo.

Um programa tocou por 3 s, e outro o capturou de cada jeito. Deu o mesmo num PC com Windows 11 e um fone, e no Windows Server 2022 e no 2025:

| Busca | Som ouvido |
| --- | --- |
| A cada 10 ms | 100% |
| A cada 30 ms | 99% |
| A cada 66 ms | 45% |
| A cada 200 ms | 15% |
| A cada aviso do Windows | 100% |

Agora o Windows avisa o motor a cada pedaço pronto, e o motor o busca na hora, enquanto alguém quer ouvir o jogo. Um jogo em silêncio continua sendo conferido só duas vezes por segundo.

Os testes em `crates/stapes-engine/tests/sound` repetem essas três coisas a cada mudança na `main`, no áudio do Windows 10 e do 11.
