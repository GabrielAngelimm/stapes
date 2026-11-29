# 0001. Separar motor e interface em dois processos

- Status: Aceito
- Data: 2026-11-29

## Contexto

O Stapes fica ligado o dia inteiro. Quem joga desinstala qualquer programa que pese em segundo plano. Ao mesmo tempo, a interface precisa ser muito bonita e fluida, o que pede uma pilha de interface rica (WebView). Um WebView ocupa de 60 a 120 MB enquanto existe.

## Decisão

Dois executáveis:

- `stapes-engine.exe`: ícone da bandeja, atalhos, áudio, Steam, banco local e comunidade. Sempre ligado, sem interface gráfica além do ícone.
- `stapes-ui.exe`: Tauri. Iniciado pelo motor quando o jogador clica no ícone, aquecido por 10 minutos e encerrado depois disso.

Os dois conversam por named pipe ([ADR 0006](0006-ipc-pipe-json.md)).

## Alternativas consideradas

- **Um processo Tauri só, escondendo a janela**: o WebView continuaria vivo, de 60 a 120 MB o tempo todo.
- **Um processo Tauri destruindo a janela**: reduz a memória, mas um travamento da interface derruba a proteção de áudio.
- **Interface nativa (Slint, WinUI 3) no mesmo processo**: mais leve, mas o visual do design system teria de ser refeito à mão e iterar no design ficaria lento.

## Consequências

- Motor fechado em cerca de 10 a 15 MB; a interface só custa memória quando está na tela.
- Um travamento na interface não afeta o áudio.
- A primeira abertura do painel leva cerca de 400 ms (o WebView nasce); as seguintes, menos de 100 ms.
- Existe um contrato entre processos para manter versionado.
