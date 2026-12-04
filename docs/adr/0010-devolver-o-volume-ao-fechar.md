# 0010. Devolver o volume quando o jogo fecha

- Status: Aceito. O [0011](0011-quem-mexeu-no-volume.md) revisa o que uma mudança de volume significa e o que é um volume no diário
- Data: 2026-12-02
- Revisa: [0005](0005-banco-local-e-diario.md)

## Contexto

O Windows tem um volume só por jogo no mixer, e ele guarda o último valor mesmo depois de o jogo fechar. O [ADR 0005](0005-banco-local-e-diario.md) deixava o volume do Stapes lá e só devolvia o do jogador quando o motor encerrava com o jogo aberto. Resultado: sair do Stapes ou desinstalá-lo com os jogos fechados deixava todos eles baixos para sempre, apesar de o menu prometer "Sair e devolver os volumes".

Também faltava reconhecer uma mudança feita pelo jogador. O primeiro volume registrado valia para sempre, então um jogo que o jogador abaixasse no mixer do Windows voltava ao volume antigo.

Um teste mudo, com um processo tocando silêncio digital, mostrou como o Windows se comporta:

- O valor guardado é exatamente o último que foi aplicado.
- Dá para mudar o volume de uma sessão que já fechou. O Windows guarda o novo valor quando ninguém mais segura a sessão.
- Se outro programa ainda segura a sessão fechada, a abertura seguinte mostra o último volume de quando ela tocava, ou seja, o do Stapes.

## Decisão

**Um volume que o Stapes não aplicou é uma escolha do jogador.** O diário guarda, para cada executável, o volume do jogador (`original`) e o último que o Stapes aplicou (`applied`).

- **Jogo fecha, ou o motor encerra:** o volume do jogador volta para o mixer.
- **Jogo abre:** se o mixer mostra o `applied`, sobrou do Stapes e vale o `original`. Se mostra outro valor, ele é o volume do jogador.
- **Jogo tocando:** a cada segundo, o motor confere se o controle do mixer continua onde ele o deixou. Se não está, o jogador mexeu, e o novo volume dele é calculado a partir do ganho em vigor.

O `applied` não muda quando o volume é devolvido. Se o Windows não guardar a devolução, é ele que a próxima abertura mostra, e ele não pode ser confundido com uma escolha do jogador: cada abertura baixaria o jogo mais um pouco.

## Alternativas consideradas

- **Apagar o registro quando o jogo fecha.** Simples, mas cai no problema acima: um volume que sobrou do Stapes viraria o volume do jogador.
- **Devolver também quando o Windows desliga.** O Windows encerra os programas em qualquer ordem. Devolver com o jogo ainda tocando seria um susto no desligamento, e o registro já resolve na abertura seguinte.

## Consequências

- Com o Stapes fechado, os jogos tocam como se ele nunca tivesse existido.
- O jogador pode usar o mixer do Windows normalmente, com o jogo aberto ou fechado.
- O motor acorda uma vez por segundo enquanto há um jogo aberto. Sem jogo, ele só acorda com um evento.
- Um caso continua aberto: desligar o PC ou perder o motor com um jogo aberto e desinstalar o Stapes antes de abrir esse jogo de novo. O desinstalador precisa devolver esses volumes (fase 5).
- Um jogo que muda o próprio volume no mixer ao abrir parece o jogador mexendo no controle, e perde a proteção naquela sessão. Nenhum jogo testado faz isso; está no [roteiro](../roadmap.md) para ser tratado antes do beta.
