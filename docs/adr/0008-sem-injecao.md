# 0008. Usar só as APIs públicas de áudio do Windows

- Situação: Aceita
- Data: 2026-11-29

## Contexto

Muitos jogos usam anti-cheat (BattlEye, Easy Anti-Cheat, Vanguard). Ler a memória de um jogo, pôr uma DLL nele ou interceptar as chamadas dele pode custar a conta de quem joga.

## Decisão

O Stapes não abre o processo do jogo para ler nem escrever na memória dele, não injeta código e não instala driver. Ele usa só APIs públicas de áudio: as sessões e o volume de cada uma, como o mixer do Windows, e a captura do som de um programa, como os apps de gravação. Do processo, ele só pergunta o caminho do executável.

## Alternativas

- **Processar o som do jogo, como um limitador de verdade.** Pediria um driver de áudio ou um APO.

## Consequências

- Para um anti-cheat, o Stapes é como um mixer de volume ou um app que grava o jogo. O Rainbow Six Siege, com BattlEye, rodou sem aviso nenhum ([teste](../pesquisa/primeiro-som.md)).
- O mixer só abaixa. Um jogo mais baixo que o volume do jogador fica como está.
- Um programa que toca em modo exclusivo não passa pelo mixer, e o Stapes não o alcança.
