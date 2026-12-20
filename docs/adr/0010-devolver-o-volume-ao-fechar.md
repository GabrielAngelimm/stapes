# 0010. Devolver o volume quando o jogo fecha

- Situação: Aceita. A [0011](0011-quem-mexeu-no-volume.md) revisa o que uma mudança de volume significa e o que é um volume no diário
- Data: 2026-12-02
- Revisa: [0005](0005-banco-local-e-diario.md)

## Contexto

O Windows guarda um volume por jogo no mixer, e ele continua lá depois que o jogo fecha. A [0005](0005-banco-local-e-diario.md) só devolvia o volume quando o motor saía com o jogo aberto. Fechar o Stapes, ou desinstalá-lo, deixava baixos todos os jogos que já tinham passado por ele.

Também faltava reconhecer uma mudança do jogador. O primeiro volume registrado valia para sempre, então um jogo que ele abaixasse no mixer voltava ao volume antigo.

Um teste mudo, com um programa tocando silêncio, mostrou como o Windows se comporta:

- O valor guardado é exatamente o último que foi aplicado.
- Dá para mudar o volume de uma sessão que já fechou. O Windows guarda o valor novo quando ninguém mais segura a sessão.
- Se outro programa ainda a segura, a abertura seguinte mostra o último volume de quando ela tocava, ou seja, o do Stapes.

## Decisão

**Um volume que o Stapes não aplicou é uma escolha do jogador.** O diário guarda o volume do jogador (`original`) e o último que o Stapes aplicou (`applied`).

- **O jogo fecha, ou o motor sai:** o volume do jogador volta para o mixer.
- **O jogo abre:** se o mixer mostra o `applied`, ele sobrou do Stapes, e vale o `original`. Se mostra outro valor, ele é o volume do jogador.

O `applied` não muda quando o volume é devolvido. Se o Windows não guardar a devolução, é ele que a próxima abertura mostra, e confundi-lo com uma escolha do jogador baixaria o jogo mais um pouco a cada vez.

## Alternativas

- **Apagar o registro quando o jogo fecha.** É simples, mas um volume que sobrou do Stapes passaria por volume do jogador.
- **Devolver também quando o Windows desliga.** O Windows encerra os programas em qualquer ordem, e devolver com o jogo ainda tocando seria um susto no desligamento. O registro resolve isso na abertura seguinte.

## Consequências

- Com o Stapes fechado, os jogos tocam como se ele nunca tivesse existido.
- O jogador pode usar o mixer do Windows normalmente, com o jogo aberto ou fechado.
- Sobra um caso: o computador desliga com um jogo aberto, e o Stapes é desinstalado antes de esse jogo abrir de novo. Aí o jogo fica baixo no mixer, e só o jogador pode subir o controle dele.
