# 0015. Ler o controle de um jogo que acabou de abrir

- Situação: Aceita
- Data: 2026-12-20
- Revisa: [0011](0011-quem-mexeu-no-volume.md)

## Contexto

A [0011](0011-quem-mexeu-no-volume.md) põe o volume de volta embaixo da proteção quando o aviso do Windows diz que o jogo mexeu nele. Com o motor e um jogo de mentira, esse aviso levou de 7 a 12 ms, e de 99 a 670 ms com o primeiro jogo depois que o motor abriu. O jogo mais rápido medido toca 8 ms depois de abrir o áudio ([pesquisa](../pesquisa/primeiro-som.md)).

Então um jogo que se dá um volume ao abrir tocava os primeiros sons acima da proteção. O teste do app instalado mostrou isso. O jogo de mentira se pôs a 1% e começou a tocar a 1%, e não a 0,25%.

## Decisão

**No primeiro segundo de cada sessão, o motor também lê o controle de volume a cada 1 ms.** Uma thread só lê, e avisa o orquestrador quando o valor muda. O orquestrador lê de novo e compara com o que o próprio Stapes pôs ali, porque só ele sabe disso. Uma mudança que não é do Stapes é do jogo, como na [0011](0011-quem-mexeu-no-volume.md). A exceção é um mixer em primeiro plano, porque o jogador pode estar arrastando o controle. Aí vale o que o aviso do Windows disser.

## Alternativas

- **Documentar o limite.** A proteção na primeira vez é a razão de ser do Stapes.
- **Ler no laço do orquestrador.** A espera dele pode acordar até 15,6 ms depois da hora, tarde para um jogo que toca em 8 ms.
- **A thread corrigir o volume sozinha.** Ela não sabe o que o Stapes pôs no controle. No teste, tomou a volta gradual do volume, ao fechar, por uma mudança do jogo.

## Consequências

- Um jogo de mentira que se põe a 50% 2 ms depois de abrir começa a tocar atrás da proteção. O teste `a_game_that_gives_itself_a_volume_as_it_opens_is_behind_the_shield_before_its_first_sound` confere isso no Windows de verdade.
- Cada sessão que abre custa umas mil leituras do controle no primeiro segundo.
- O aviso do Windows chega depois e repete a correção, sem mexer no volume. Ela conta mais uma vez para o limite de 500 da [0011](0011-quem-mexeu-no-volume.md).
- Depois do primeiro segundo, uma mudança feita pelo jogo ainda espera o aviso do Windows.
