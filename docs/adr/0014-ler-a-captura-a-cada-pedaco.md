# 0014. Ler a captura a cada pedaço que o Windows entrega

- Situação: Aceita
- Data: 2026-12-20

## Contexto

Para medir um jogo e mostrar o som dele ao vivo, o motor captura só o som do processo do jogo ([0008](0008-sem-injecao.md)). Ele pedia ao Windows 200 ms de som e o buscava 15 vezes por segundo, o ritmo do medidor do painel.

Um teste mostrou que, para um programa, o Windows guarda só os últimos 30 ms, em pedaços de 10 ms, seja qual for o pedido. O resto se perde sem aviso, e a contagem do som segue como se nada faltasse. Buscando a cada 66 ms, o motor ouvia 45% do jogo, e uma medição de 20 s levava uns 45 s de jogo. Um jogo em repouso, conferido duas vezes por segundo, era ouvido em 6% ([pesquisa](../pesquisa/primeiro-som.md)).

## Decisão

**O Windows avisa o motor a cada pedaço pronto, e o motor o busca na hora**, enquanto a medição ou uma janela quer ouvir o jogo. Quem ouve continua recebendo o som 15 vezes por segundo, junto. Um jogo em repouso continua sendo conferido duas vezes por segundo, sem acordar a cada pedaço.

## Alternativas

- **Buscar a cada 20 ms.** Daria certo no papel, mas o Windows pode acordar uma espera até 15,6 ms depois da hora, e 20 ms mais esse atraso passa de 30 ms.
- **Uma thread só para buscar o som, com um buffer próprio.** Esconderia o limite do Windows dentro da captura, mas acordaria 100 vezes por segundo mesmo com o jogo em repouso, e seria mais uma thread por jogo.

## Consequências

- A medição dura o que diz: 20 s de som são 20 s de jogo.
- Enquanto alguém ouve um jogo, a thread dele acorda 100 vezes por segundo, e não 15. O custo segue abaixo dos [limites](../desempenho.md).
- O teste `nothing_the_game_plays_is_lost`, em `crates/stapes-engine/tests/sound`, confere no Windows de verdade que nada se perde.
