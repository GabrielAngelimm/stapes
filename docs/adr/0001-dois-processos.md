# 0001. Separar motor e interface em dois processos

- Situação: Aceita
- Data: 2026-11-29

## Contexto

O Stapes fica ligado o dia inteiro, e quem joga desinstala o que pesa em segundo plano. Ao mesmo tempo, a interface precisa ser muito bonita e fluida, o que pede uma tecnologia rica como a da web. Uma WebView ocupa de 60 a 120 MB enquanto existe.

## Decisão

Dois programas:

- `stapes-engine.exe`, sempre ligado: áudio, Steam, banco local e o ícone ao lado do relógio.
- `stapes-ui.exe`, a interface. O motor a inicia quando o jogador clica no ícone, e ela fecha depois de 10 minutos sem uso.

Os dois conversam por named pipes ([0006](0006-ipc-pipe-json.md)).

## Alternativas

- **Um programa só, escondendo a janela.** A WebView continuaria viva, e os 60 a 120 MB também.
- **Um programa só, destruindo a janela.** Gasta menos memória, mas um travamento da interface derrubaria a proteção.
- **Interface nativa (Slint, WinUI 3) no mesmo programa.** É mais leve, mas o design teria de ser refeito à mão, e mudá-lo ficaria lento.

## Consequências

- O motor ocupa poucos megabytes, e a interface só custa memória quando está na tela.
- Um travamento da interface não afeta o áudio.
- A primeira abertura do painel leva cerca de meio segundo, porque a WebView nasce ali.
- Existe um contrato entre os dois, que precisa de versão.
