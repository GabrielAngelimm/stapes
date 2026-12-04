# 0011. Saber quem mexeu no volume

- Status: Aceito
- Data: 2026-12-03
- Revisa: [0010](0010-devolver-o-volume-ao-fechar.md), [0004](0004-nucleo-funcional.md)

## Contexto

O [ADR 0010](0010-devolver-o-volume-ao-fechar.md) tratava todo volume que o Stapes não aplicou como escolha do jogador, e avisava do ponto fraco: um jogo que muda o próprio volume ao abrir perderia a proteção. Nenhum jogo testado fazia isso.

O For Honor faz. Em 2026-12-03 ele abriu a sessão principal a −12 dB e, 34 s depois, uma segunda sessão no mesmo processo, a do chat de voz. Ela também abriu a −12 dB, e 1,6 s depois foi a 100% sozinha. O motor achou que o jogador tinha mexido e deixou. O mesmo teste mostrou mais três problemas:

- As duas sessões dividiam um registro no diário, que é por executável. O volume de uma apagava o da outra.
- Cada sessão tinha a sua medição, ouvindo o mesmo processo duas vezes.
- O jogo fica mudo fora de foco. Depois de 5 minutos sem som, as medições desistiam, e o jogo ficava 12 dB mais baixo até ser aberto de novo.

O Windows diz quem mudou um volume. Cada mudança chega por `IAudioSessionEvents` com a assinatura (um GUID) que o programa passou ao mudar:

| Quem muda | Assinatura |
| --- | --- |
| O mixer clássico do Windows | Um GUID próprio, diferente a cada vez que abre |
| Um programa que muda o próprio volume sem assinar | Zerada |
| O Stapes | A dele, fixa |

## Decisão

**O que uma mudança de volume significa depende de quem a fez.**

- **O jogador** (qualquer assinatura que não seja a do Stapes nem a zerada): o controle fica onde ele deixou. O volume dele é calculado a partir do ganho em vigor, como antes.
- **O próprio jogo** (assinatura zerada): o volume que ele escolheu passa a ser o dele sem o Stapes, e o ganho do Stapes volta na hora por cima. Um jogo que insistir mais de 500 vezes na mesma sessão tem a última palavra, para os dois não brigarem para sempre.

O motor é avisado pelo Windows, sem conferir de segundo em segundo. O registro no diário e o recomeço de uma medição esperam a verificação de 1 s, para um controle arrastado contar como uma mudança só.

**O diário guarda cada volume que o Windows guarda**: um por jogo, tipo de sessão e saída de áudio. Um registro antigo, por executável, ainda vale na primeira abertura.

**Há uma medição por jogo, e ela não desiste.** Ela ouve o processo inteiro pelo volume da sessão principal, a primeira que o jogo abriu, e o resultado vale para todas. Com o jogo mudo por mais de 5 s, confere só duas vezes por segundo. Se o Windows tirar a captura (uma saída que sumiu), tenta de novo a cada 5 s. A tela diz quando está esperando o jogo tocar, e mostra um jogo com várias sessões uma vez só.

**O núcleo responde com o ganho, não com uma lista de efeitos.** Com uma medição por jogo, e não por sessão, `StartMeasuring`, `StopMeasuring` e `SaveProfile` deixaram de ser assunto da sessão. Sobrou `SetGain`, e uma lista de um item só é um valor: `tick`, `set_adjustment` e `set_policy` devolvem o ganho novo, se mudou. O núcleo continua puro, como no ADR 0004.

## Alternativas consideradas

- **Tratar qualquer mudança logo depois da abertura como sendo do jogo.** Não precisa de assinatura, mas um jogo pode mudar o volume a qualquer momento (o controle dele nas opções), e o palpite erraria com o mixer aberto.
- **Corrigir o volume dentro do aviso do Windows.** Economizaria uma troca de thread, mas a documentação proíbe chamadas que bloqueiam ali. Passando pela orquestração, a correção levou 0,24 ms no teste.

## Consequências

- O escudo vale mesmo contra o próprio jogo. No teste mudo, uma sessão que se pôs a 100% ficou 0,24 ms acima do escudo.
- O controle de volume dentro de um jogo continua funcionando, inclusive quando ele mexe no mixer.
- Um jogo que assine as próprias mudanças com um GUID qualquer ainda parece o jogador. O log diz quem mexeu, e a regra ganha esse caso se um jogo real fizer isso.
- Falta conferir a assinatura da página de som das Configurações do Windows 11.
