# Orçamento de desempenho

O Stapes só é usado se ninguém perceber que ele está ligado. Estes números são requisito, não meta: um PR que estoura um orçamento não entra.

## Motor (`stapes-engine.exe`)

| Situação | CPU | Memória (working set) | Como é medido |
| --- | --- | --- | --- |
| Parado, nenhum jogo aberto | < 0,1% | < 15 MB | Monitor de recursos, 10 min |
| Protegendo 1 jogo (perfil conhecido) | < 0,2% | < 15 MB | Idem, com um jogo aberto |
| Medindo 1 jogo | < 1% | < 20 MB | Idem, durante os 20 s de medição |
| Painel aberto, medidor a 15 quadros/s | < 1% | < 20 MB | Idem, com o painel aberto |
| Tempo entre a sessão nascer e o volume ser aplicado | < 5 ms | n/a | Log com timestamps de alta resolução (fase 0) |
| Inicialização com o Windows | < 300 ms até o ícone aparecer | n/a | Log de inicialização |

## Interface (`stapes-ui.exe`)

| Situação | Meta |
| --- | --- |
| Primeira abertura do painel | < 450 ms até o primeiro quadro |
| Abertura com a interface aquecida | < 100 ms |
| Animações | 60 quadros/s, sem quadro perdido no medidor e nas molas |
| Memória enquanto aberta | < 120 MB (WebView2 incluído) |
| Memória depois de 10 min sem uso | 0: o processo é encerrado |

### Medido

2026-11-30, Windows 11, sem jogo aberto, interface em release com a página embutida. O painel conta como aberto quando a janela fica visível já com o estado do motor.

| Situação | Medido | Orçamento |
| --- | --- | --- |
| Primeira abertura do painel | 401 a 477 ms em 8 aberturas, metade abaixo de 420 ms | < 450 ms: **no limite** |
| Abertura com a interface aquecida | 29 a 30 ms | < 100 ms |
| Memória enquanto aberta | 98,8 MB privados, somando os 7 processos da WebView2 | < 120 MB |
| CPU com o painel aberto e parado | 2,97% de um núcleo, nos 10 s depois de abrir | n/a |
| Motor parado, antes de qualquer jogo | 13,7 MB | < 15 MB |
| Motor parado, depois de medir um jogo | 21,0 MB (5,4 MB privados) | < 15 MB: **estourado** |
| Motor parado, em 2026-12-02 | 0 ms de CPU em 20 s, 2,3 MB privados | < 0,1% |
| Primeira abertura do painel, em 2026-12-03, com as capas | 522 ms na primeira, depois 434 a 464 ms em 5 aberturas | < 450 ms: **no limite** |
| Painel aberto e parado, em 2026-12-03, com as capas | 100,9 MB privados, 0% de CPU | < 120 MB |
| Painel e janela principal juntos, em 2026-12-03 | 155,6 MB privados, 0% de CPU parados | < 120 MB: **estourado** |
| Janela principal com o medidor ao vivo e o For Honor aberto, em 2026-12-03 | 157 a 221 MB privados, 6 a 33% de um núcleo enquanto o medidor anda | < 120 MB: **estourado** |
| Motor medindo o For Honor mudo, em 2026-12-03 | 0,2% de um núcleo, 5,6 MB privados | < 1% |
| Motor medindo o Unravel Two tocando, em 2026-12-03 | 0,5% de um núcleo, 6,1 MB privados | < 1% |
| Motor protegendo o Unravel Two por 25 min, em 2026-12-03 | 0,01% de um núcleo, 5,4 MB privados, 20,3 MB de working set | < 0,2% de CPU; < 15 MB: **estourado** |

O estouro do motor vem das bibliotecas de áudio do Windows carregadas para a captura: continuam mapeadas depois que a medição termina. São páginas compartilhadas, mas o orçamento conta o working set. Fica para o ajuste fino de desempenho (módulo 19), junto com a primeira abertura do painel, que precisa de folga.

Medições anteriores, de 2026-11-29, foram descartadas: sem a feature `custom-protocol`, o executável carregava a página do servidor de desenvolvimento do Vite, que não é o que o jogador recebe. Depois que o PC reiniciou e o servidor não estava mais no ar, as janelas passaram a abrir em branco, e foi assim que o erro apareceu.

Duas escolhas seguram esses números:

- **Cada janela nasce quando é usada.** O painel e o aviso são janelas separadas, e cada WebView custa cerca de 45 ms na abertura e dezenas de MB. Abrir o painel não cria a janela do aviso, e vice-versa.
- **A WebView2 roda sem GPU** (`--disable-gpu`). O processo de GPU sozinho somava uns 70 MB, e desenhar por software uma janela de 360 px é barato. Falta conferir os 60 quadros/s do medidor com um jogo tocando: se cair, a troca volta para a mesa.

A medição é feita com scripts em PowerShell: o cronômetro vai do início do processo até a janela do painel ficar visível, e a memória soma a árvore de processos da interface.

## Disco e rede

- Instalador menor que 10 MB.
- Banco local menor que 5 MB com 1.000 jogos.
- Nenhuma chamada de rede durante uma partida. Perfis da comunidade são baixados quando um jogo é instalado ou atualizado.

## Regras que mantêm os números

- O motor não tem loop de varredura: sem jogo aberto, dorme até uma notificação chegar. Com um jogo aberto, acorda uma vez por segundo; só durante a rampa de ganho, 15 vezes.
- A captura de áudio existe só enquanto um jogo é medido, e só para aquele processo. Um jogo mudo é conferido duas vezes por segundo, não vinte.
- O medidor só existe enquanto uma janela está na tela (`WatchMeters`). Uma janela que fecha sem avisar também o desliga.
- As janelas da interface são criadas sob demanda, nunca todas na abertura.
- Nada de runtime assíncrono no motor: threads dedicadas e canais.
- Toda dependência nova entra com justificativa no commit. O tamanho dos binários passa a ser verificado no CI junto com o instalador (fase 5); hoje são 3,6 MB do motor e 5,2 MB da interface.
