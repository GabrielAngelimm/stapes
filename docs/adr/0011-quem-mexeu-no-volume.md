# 0011. Saber quem mexeu no volume

- Situação: Aceita. A [0013](0013-mixers-que-nao-assinam.md) trata os mixers que não assinam, e a [0015](0015-ler-o-controle-de-um-jogo-que-abriu.md), o primeiro segundo de cada sessão
- Data: 2026-12-03
- Revisa: [0010](0010-devolver-o-volume-ao-fechar.md), [0004](0004-nucleo-funcional.md)

## Contexto

A [0010](0010-devolver-o-volume-ao-fechar.md) tratava todo volume que o Stapes não aplicou como escolha do jogador. O ponto fraco era um jogo que muda o próprio volume, porque ele perderia a proteção.

O For Honor faz isso. Ele abre a sessão principal e, 34 s depois, outra, a do chat de voz, que 1,6 s depois vai a 100% sozinha. O motor achou que era o jogador e deixou. O mesmo teste mostrou mais três problemas:

- As duas sessões dividiam um registro no diário, que era por executável. O volume de uma apagava o da outra.
- Cada sessão tinha a sua medição, ouvindo o mesmo programa duas vezes.
- O jogo fica mudo fora de foco. Depois de 5 minutos sem som, a medição desistia, e ele ficava baixo até abrir de novo.

O Windows diz quem mudou um volume. Cada mudança chega por `IAudioSessionEvents` com a assinatura (um GUID) que o programa passou:

| Quem muda | Assinatura |
| --- | --- |
| Um mixer do Windows | Um GUID dele |
| Um programa que muda o próprio volume sem assinar | Zerada |
| O Stapes | A dele, sempre a mesma |

## Decisão

**O que uma mudança significa depende de quem a fez.**

- **O jogador**, com qualquer assinatura que não seja a do Stapes nem a zerada. O controle fica onde ele deixou, e o volume dele é calculado a partir do ganho em vigor. Se o volume estava deslizando, vale o ganho para onde ia, e o deslize acaba ali.
- **O próprio jogo**, com a assinatura zerada. O volume que ele escolheu passa a ser o dele sem o Stapes, e o ganho do Stapes volta na hora por cima. Um jogo que insistir 500 vezes seguidas tem a última palavra, para os dois não brigarem para sempre.

O registro no diário espera a verificação de 1 s. Assim, um controle arrastado conta como uma mudança só, e o que vale é onde ele parou.

**O diário guarda cada volume que o Windows guarda**: um por jogo, tipo de sessão e saída de áudio.

**Cada jogo tem uma medição só, e ela não desiste.** Ela ouve o programa inteiro, e o resultado vale para todas as sessões dele. Com o jogo mudo por mais de 5 s, ela confere só duas vezes por segundo. Se a saída de áudio sumir, tenta de novo a cada 5 s. A tela diz quando está esperando o jogo tocar.

**As regras respondem com o ganho, não com uma lista de efeitos.** Com a medição fora da sessão, só sobrou um efeito, e uma lista de um item é um valor.

## Alternativas

- **Tratar toda mudança logo depois da abertura como sendo do jogo.** Não precisa da assinatura, mas um jogo pode mudar o volume a qualquer momento, e o palpite erraria com o mixer aberto.
- **Corrigir o volume dentro do aviso do Windows.** Economizaria uma troca de thread, mas a documentação proíbe chamadas que bloqueiam ali. Pelo orquestrador, a correção levou 0,24 ms.

## Consequências

- A proteção vale até contra o próprio jogo. No teste mudo, uma sessão que se pôs a 100% voltou para baixo 0,24 ms depois do aviso do Windows. O aviso em si leva de 7 ms a centenas de milissegundos, e a [0015](0015-ler-o-controle-de-um-jogo-que-abriu.md) cobre esse tempo na abertura.
- O controle de volume de dentro do jogo continua funcionando, mesmo quando ele mexe no mixer.
- Um jogo que assine as próprias mudanças com um GUID ainda passa por jogador. O log diz quem mexeu, e a regra ganha esse caso se algum jogo fizer isso.
