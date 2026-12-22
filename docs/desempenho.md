# Desempenho

O Stapes só serve se ninguém perceber que ele está ligado. Os limites abaixo são requisito. Os do motor são conferidos a cada mudança na `main` (`crates/stapes-engine/tests/sound/limits.rs`). O teste do instalador mede o painel antes de cada versão (`installer/check.ps1`).

## Limites

| Motor | CPU | Memória privada |
| --- | --- | --- |
| Parado, sem jogo aberto | < 0,1% | < 10 MB |
| Protegendo um jogo | < 0,2% | < 10 MB |
| Medindo um jogo | < 1% | < 15 MB |
| Do aviso do Windows ao volume aplicado | < 5 ms | |

| Interface | Limite |
| --- | --- |
| Primeira abertura do painel | < 600 ms |
| Painel com a interface já aberta | < 100 ms |
| Memória com o painel aberto | < 120 MB |
| Memória com a janela principal aberta | < 250 MB |
| Memória depois de 10 minutos sem uso | 0 |

O instalador fica abaixo de 10 MB.

## Medido

Em 2026-12-21, no GitHub, numa máquina limpa com o Windows Server 2025, que tem o áudio do Windows 11 e uma placa de som virtual. A CPU conta o processador inteiro, como no Gerenciador de Tarefas, e a memória é a privada. O teste do motor rodou três vezes, e a tabela mostra o maior valor.

| Motor | Medido | Limite |
| --- | --- | --- |
| Parado, sem jogo aberto | 0,00% de CPU e 2,4 MB | < 0,1% e < 10 MB |
| Protegendo um jogo | 0,00% de CPU e 5,6 MB | < 0,2% e < 10 MB |
| Medindo um jogo | 0,23% de CPU e 6,0 MB | < 1% e < 15 MB |
| Do aviso do Windows ao volume aplicado | 0,26 a 0,44 ms em 24 aberturas | < 5 ms |

A interface foi medida duas vezes, no Stapes instalado. O tempo de abertura vai do início do programa até o painel aparecer.

| Interface | Medido | Limite |
| --- | --- | --- |
| Primeira abertura do painel | 505 a 789 ms em 6 aberturas, **acima do limite** em 5 | < 600 ms |
| Memória com o painel aberto | 98 e 100 MB, somando os processos da WebView2 | < 120 MB |

O instalador tem 5,2 MB.

O que o teste do instalador não mede foi medido à mão:

- **Na mesma máquina do GitHub, em 2026-12-20,** o painel com a interface já aberta levou de 67 a 68 ms em 5 cliques no ícone, e a memória foi a 0 depois de 10 minutos sem uso, porque a interface fechou. O primeiro clique depois de instalar levou 959 ms.
- **Num computador com Windows 11, em 2026-12-21,** a primeira abertura do painel levou 482 ms, e o painel e a janela principal juntos somaram 155 MB. Em 2026-12-03, no mesmo computador, eles chegaram a 221 MB com o medidor ao vivo de um jogo tocando.

## O que mantém os números

- **O motor quase não vigia.** Sem jogo aberto, ele dorme até uma notificação chegar. Com um aberto, acorda uma vez por segundo, e 15 vezes só enquanto o volume desliza. A exceção é o primeiro segundo de cada jogo, em que ele lê o controle de volume a cada 1 ms ([decisão](adr/0015-ler-o-controle-de-um-jogo-que-abriu.md)).
- **O som de um jogo só é ouvido enquanto ele é medido ou uma janela o mostra**, e só o daquele processo e dos que ele abriu. O Windows guarda só os últimos 30 ms desse som, então o motor o busca a cada pedaço de 10 ms ([pesquisa](pesquisa/primeiro-som.md)). Um jogo mudo é conferido só duas vezes por segundo.
- **O medidor ao vivo existe enquanto uma janela o mostra.** Fechada ou minimizada, ele para.
- **Cada janela nasce quando é usada.** Abrir o painel não cria a janela do aviso.
- **A WebView2 desenha pelo processador, e não pela placa de vídeo.** O processo que cuida do desenho cai de uns 70 MB para uns 15 MB, a placa fica toda para o jogo, e desenhar estas janelas custa pouco.
- **O motor passa na frente de um jogo que ocupa todos os núcleos**, para não esperar a vez enquanto o jogo carrega ([decisão](adr/0017-o-motor-passa-na-frente.md)).
- **O motor não deixa o Windows tirar da memória o que ele usa na abertura de um jogo.** Depois de horas parado, buscar essas páginas no disco atrasaria o primeiro volume.

## Como medir

Com a versão de release, sem outro jogo aberto. O tempo do primeiro volume fica no log do motor, em `%LOCALAPPDATA%\Stapes\logs\engine.log` (`latency_ms`). CPU e memória vêm do Gerenciador de Tarefas ou de `Get-Process`, somando os processos da WebView2 que a interface abre.

Os limites do motor também são um teste, que mostra o que mediu. Ele abre um jogo de mentira que toca um tom baixo, de 60 Hz, e por isso só roda quando pedido:

```powershell
cargo build --release -p stapes-audio-win --example fake_game
cargo test --release -p stapes-engine --test sound limits -- --ignored --nocapture
```
