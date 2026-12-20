# 0013. Reconhecer os mixers que não assinam

- Situação: Aceita
- Data: 2026-12-20
- Revisa: [0011](0011-quem-mexeu-no-volume.md)

## Contexto

A [0011](0011-quem-mexeu-no-volume.md) separa o jogador do jogo pela assinatura de cada mudança de volume. Um mixer assina, e um jogo não. Um teste com o motor e os mixers de verdade mostrou que nem todo mixer assina. Ele rodou no Windows Server 2022 e no 2025, que têm as Configurações do Windows 10 e as do 11:

| Onde o jogador mexe | Assinatura |
| --- | --- |
| Configurações do Windows 11 | Uma dela, que muda de uma vez para outra |
| Configurações rápidas do Windows 11 | Uma dela |
| Mixer de Volume clássico | Uma dele, nova a cada vez |
| Configurações do Windows 10 | Nenhuma |
| EarTrumpet, pelo código dele | Nenhuma |

Nos dois últimos, o motor achava que era o jogo e puxava o controle de volta. O jogador arrastava até 45%, e ele pulava para 11%.

## Decisão

**Uma mudança sem assinatura é do jogador quando um desses mixers está em primeiro plano.** Para arrastar um controle, ele precisa estar com a janela do mixer aberta e em uso. A lista fica em `crates/stapes-engine/src/mixers.rs`.

As Configurações do Windows 10 aparecem dentro de uma moldura que pertence a outro programa, então o que conta é o aplicativo dentro dela.

## Alternativas

- **Tratar como do jogador toda mudança feita com o jogo fora de foco.** Não precisaria de lista, mas muitos jogos abaixam o próprio volume justamente quando perdem o foco, e o mudo deles passaria por escolha do jogador.
- **Tratar como do jogador o que não parece um jogo.** Um arrasto e um jogo que sobe o volume aos poucos produzem a mesma sequência de valores.

## Consequências

- O mixer do Windows 10 funciona como o do 11, e o controle fica onde o jogador o deixou.
- Um mixer que não assina e não está na lista ainda passa pelo jogo. O volume que ele escolhe vira o teto, e o ganho do Stapes vale por baixo.
- Se um jogo abaixar o próprio volume no instante em que o jogador troca dele para um desses mixers, isso conta como escolha do jogador até o jogo voltar.
