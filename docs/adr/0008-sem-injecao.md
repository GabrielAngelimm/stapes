# 0008. Nenhuma injeção: usar só as APIs públicas de áudio do Windows

- Status: Aceito
- Data: 2026-11-29

## Contexto

Os jogos que o Stapes atende usam anti-cheat (BattlEye, Easy Anti-Cheat, Vanguard). Qualquer acesso à memória do jogo, DLL injetada ou hook pode causar banimento, e um app que causa banimento morre no primeiro dia.

## Decisão

O Stapes nunca abre o processo do jogo com permissão de escrita, nunca injeta código e nunca instala driver. Ele usa só as APIs que o próprio mixer de volume do Windows usa: sessões de áudio, volume por sessão e captura de áudio por processo.

## Alternativas consideradas

- **Processar o áudio do jogo (limitador de verdade)**: exigiria um driver de áudio virtual ou um APO. Fica para depois, se um dia valer a pena, e com um ADR próprio.

## Consequências

- O risco com anti-cheat é o mesmo de um mixer de volume comum: nenhum conhecido. A fase 0 testa isso com jogos reais.
- O mixer só abaixa o volume. Jogos mais baixos que o volume do jogador ficam como estão.
- A frase "não toca no jogo" entra na página da Steam.
