# 0012. Ter uma regra e um número de 0 a 100

- Situação: Aceita
- Data: 2026-12-03, revista em 2026-12-20

## Contexto

O Stapes tinha dois modos. Um deixava um jogo tocar até 4 dB acima de uma referência, e o outro levava todos até ela. As telas mostravam LUFS e dB, com números negativos.

Quem testou não entendeu o que era a referência, o que significava −21, nem por que um jogo acima dela não era baixado. O valor da referência também nunca tinha sido escolhido por ninguém. Era o inicial do código.

## Decisão

**Uma regra.** O jogador tem um volume, "Seu volume". Um jogo mais alto é baixado até ele. Um mais baixo fica como está, porque o Stapes só abaixa ([0008](0008-sem-injecao.md)).

**Um número de 0 a 100, em que o dobro soa como o dobro do volume.** Ele aparece no lugar de LUFS e dB em todas as telas:

```
número = 100 × 2^((LUFS + 10) / 10)
```

Para a maioria das pessoas, 10 dB a mais soam como o dobro do volume, e −10 LUFS é tão alto quanto os jogos mais altos. O meio da escala, 50, é −20 LUFS, e vale até o jogador escolher.

| Jogo | Medido | Número |
| --- | --- | --- |
| Unravel Two | −32,0 LUFS | 22 |
| Resident Evil 5 | −20,1 LUFS | 50 |
| Rainbow Six Siege, com o volume que o jogador deixou nele | −17,5 LUFS | 59 |
| Um jogo muito alto | −12,0 LUFS | 87 |

A conversão fica só na interface (`apps/ui/src/lib/levels.ts`). O motor, o banco e as mensagens continuam em LUFS e dB, as unidades em que a conta é exata. "Detalhes", na página de um jogo, ainda as mostra.

**O jogador escolhe o volume dele ouvindo.** "Seu volume" toca uma cena de jogo, que só começa quando ele clica e entra do silêncio. A tela mostra, na mesma escala, o que acontece com cada jogo enquanto o controle anda.

**O Stapes protege todos os jogos, e o jogador pode tirar um.** Quem joga um competitivo pode querer ouvi-lo acima do próprio volume.

- "Desligar a proteção" pergunta antes e diz o que muda: para que número o jogo vai, e que o Stapes não o segura se um dia ele abrir alto demais.
- O volume sobe em 3 s, sem degrau. Da próxima abertura em diante, o Stapes não toca nesse jogo.
- "Volume deste jogo" é o meio-termo. Muda só aquele jogo, até o volume original dele, e mantém a proteção.

**O que não é jogo sai da biblioteca.** A Steam também vende programas. "Não é um jogo" os tira da lista, e o Stapes não mexe mais no som deles. Ficam num filtro à parte, de onde dá para trazê-los de volta.

## O que o Stapes não sabe

Ele ouve só o som final do jogo. Um Rainbow Six que o jogador ajustou por dentro e um que já vem naquele volume soam iguais, então não dá para adivinhar que 59 é de propósito. Quem sabe é o jogador, e é ele que diz.

Ele também mede uma vez só, para não pesar durante a partida. Depois de mudar o volume dentro do jogo, é preciso pedir "Medir de novo".

O que toca num launcher, ou só um menu muito baixo (abaixo de −35 LUFS), não diz quão alto o jogo é. Essa medição vale até ele fechar. Da próxima vez, ele abre protegido e é medido de novo.

## Alternativas

- **Manter a margem de 4 dB.** Era uma segunda regra, e o número da referência não era o volume em que os jogos paravam.
- **Porcentagem.** Parece o volume do Windows, que é outra coisa: 50% lá não é 50 aqui.
- **Guardar o volume de cada jogo como um número fixo.** Ao trocar de fone e mudar "Seu volume", os jogos ajustados ficariam para trás. O ajuste é relativo, e o número acompanha.
- **Chamar a exceção de "Nunca baixar".** Foi o primeiro nome. Dizia o que o Stapes deixa de fazer, e o botão de volta não era o contrário dele.
- **Um tom ou um ruído como som de teste.** Ninguém joga ouvindo ruído rosa. A cena tem passos, música, chuva e uma explosão ao longe, toda gerada por `tools/scene/scene.py`, então não há nada para licenciar.
- **Descobrir sozinho o que não é jogo.** O tipo está num arquivo binário da Steam sem documentação, que já mudou de formato.

## Consequências

- Um jogo só um pouco acima do volume do jogador, que antes passava, agora é baixado.
- "Seu volume" vai de 20 a 90, e o ajuste de um jogo, de −24 a +24 dB, para alcançar o volume original de qualquer um.
- Com só um jogo sem proteção aberto, o ícone mostra que o Stapes está à espera, porque ele não está protegendo nada.
