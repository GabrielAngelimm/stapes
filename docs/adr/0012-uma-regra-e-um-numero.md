# 0012. Uma regra e um número de 0 a 100

- Status: Aceito
- Data: 2026-12-03

## Contexto

O Stapes tinha dois modos. "Contra susto" deixava um jogo tocar até 4 dB acima da referência, e "Nivelar todos" levava todos até ela. As telas mostravam LUFS e dB, com números negativos e zero.

Quem usa não entendeu: o que é a referência, o que significa −21, por que o Unravel Two ficou em 0 dB e não em −11, e por que um jogo acima da referência não era baixado. A referência de −21 LUFS também nunca foi escolhida por ninguém: era o valor inicial do código.

## Decisão

**Uma regra.** O jogador tem um volume, "Seu volume". Um jogo mais alto é baixado até ele. Um mais baixo fica como está, porque o Stapes só abaixa ([ADR 0008](0008-sem-injecao.md)). Não há mais modos nem margem.

**Um número de 0 a 100, em que o dobro soa como o dobro do volume.** Ele substitui LUFS e dB em todas as telas:

```
número = 100 × 2^((LUFS + 10) / 10)
```

10 dB a mais soam, para a maioria das pessoas, como o dobro do volume, e −10 LUFS é tão alto quanto os jogos mais altos. O meio da escala, 50, é −20 LUFS e vale até o jogador escolher.

| Jogo | Medido | Número |
| --- | --- | --- |
| Unravel Two | −32,0 LUFS | 22 |
| For Honor | −27,0 LUFS | 31 |
| Resident Evil 5 | −20,1 LUFS | 50 |
| Rainbow Six Siege, como o jogador o deixou | −17,5 LUFS | 59 |
| Um jogo muito alto | −12,0 LUFS | 87 |

A conversão fica só na interface (`apps/ui/src/lib/levels.ts`). O motor, o banco e o contrato continuam em LUFS e dB, as unidades em que o cálculo é exato. "Detalhes técnicos", no detalhe do jogo, ainda as mostra.

**O jogador escolhe o volume dele ouvindo, ou a partir de um jogo.** A seção "Seu volume" toca uma cena, que só começa quando ele clica e entra do silêncio. Também lista os jogos medidos na mesma escala, com "Usar este". Até ele escolher, a biblioteca o convida.

**Um jogo pode sair da regra.** "Volume deste jogo" muda só aquele jogo, até o volume original dele. "Deixar como está" faz o Stapes não mexer mais nele, nem na primeira abertura.

## O que o Stapes não sabe

O Stapes ouve só o som final do jogo. Um Rainbow Six que o jogador ajustou nas opções do jogo e um que já vem nesse volume soam iguais para ele. Por isso não dá para adivinhar que 59 é de propósito: o jogador precisa dizer, com "Usar como meu volume" ou "Deixar como está".

Ele também mede só na primeira abertura, para não pesar durante a partida. Depois de mudar o volume dentro do jogo, é preciso pedir "Medir de novo".

## Alternativas consideradas

- **Manter a margem de 4 dB.** Deixava o Rainbow Six como estava, mas era uma segunda regra, e o número da referência não era o volume em que os jogos paravam.
- **Ignorar diferenças de até 1 dB.** Ninguém ouve essa diferença, e a regra deixaria de bater com os números na tela.
- **Porcentagem.** Parece o volume do Windows, que é outra coisa: 50% lá não é 50 aqui.
- **Guardar o volume de cada jogo como um número fixo.** Ao trocar de fone e mudar "Seu volume", os jogos ajustados ficariam para trás. O ajuste continua relativo, e o número mostrado acompanha.
- **Um tom ou ruído como som de teste.** Ninguém joga ouvindo ruído rosa. A cena tem passos, música, chuva e uma explosão ao longe, toda gerada por `tools/scene/scene.py`, então não há nada para licenciar.

## Consequências

- O contrato vai para a versão 4: saem os modos e entra `referenceChosen`.
- A referência guardada é apagada na atualização, porque queria dizer outra coisa. Vale 50 até o jogador escolher.
- Um jogo um pouco acima do volume do jogador, que o "Contra susto" deixava passar, agora é baixado.
- Os limites de "Seu volume" são 20 e 90, e o ajuste de um jogo vai de −24 a +24 dB, para alcançar o volume original de qualquer um.
- Fica em aberto usar as horas de jogo que a Steam guarda neste PC para sugerir "Deixar como está" em um jogo que o jogador já jogava antes do Stapes.
