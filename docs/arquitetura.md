# Arquitetura

O Stapes baixa o som de um jogo alto demais antes do primeiro estouro, e quase não usa o computador enquanto espera. Este documento mostra como ele é montado. Cada decisão cara de desfazer tem um registro próprio em [`adr/`](adr).

## O que molda o resto

| O que ele precisa | O que isso pede |
| --- | --- |
| Agir antes do primeiro som | O motor decide na própria thread em que o Windows avisa que um áudio abriu, com o que já está na memória ([0009](adr/0009-decisao-na-thread-do-windows.md)), e passa na frente de um jogo que carrega ([0017](adr/0017-o-motor-passa-na-frente.md)) |
| Não pesar em segundo plano | O motor é nativo e dorme até ser chamado ([0002](adr/0002-motor-em-rust.md)). A interface é outro programa, que só existe enquanto alguém olha para ela ([0001](adr/0001-dois-processos.md)) |
| Não dar motivo a um anti-cheat | Só APIs públicas de áudio: as do mixer do Windows e a captura que os apps de gravação usam. Nada entra no processo do jogo ([0008](adr/0008-sem-injecao.md)) |
| Nunca deixar um jogo preso num volume baixo | Um diário guarda o volume do jogador, que volta quando o jogo fecha, mesmo depois de um travamento ([0005](adr/0005-banco-local-e-diario.md), [0010](adr/0010-devolver-o-volume-ao-fechar.md)) |
| Ser entendido de relance | Uma regra e um número de 0 a 100 ([0012](adr/0012-uma-regra-e-um-numero.md)) |

## As peças

```mermaid
flowchart LR
    jogo(["Jogo"]) -- "abre um áudio" --> windows["Áudio do Windows"]
    subgraph motor ["stapes-engine.exe, sempre ligado"]
        rapido["Caminho rápido"] --> dono["Orquestrador"]
        dono <--> nucleo["Regras de ganho"]
        dono <--> medida["Medição"]
        dono <--> banco[("SQLite")]
    end
    windows -- "avisa" --> rapido
    rapido -- "primeiro volume" --> windows
    subgraph interface ["stapes-ui.exe, só quando aberta"]
        janelas["Painel, aviso e janela principal"]
    end
    dono <-- "dois named pipes" --> janelas
```

| Pasta | O que tem |
| --- | --- |
| `crates/stapes-core` | As regras: unidades de áudio, quanto baixar, o que acontece com cada sessão. Não conhece Windows, Steam, disco nem rede |
| `crates/stapes-loudness` | Quão alto um jogo é, pela norma EBU R128 |
| `crates/stapes-steam` | Os arquivos da Steam, e de qual jogo é um executável |
| `crates/stapes-ipc` | As mensagens entre o motor e a interface |
| `crates/stapes-store` | O banco local, com as migrações e o diário de volumes |
| `crates/stapes-audio-win` | O áudio do Windows: sessões, volume, quem mexeu nele e a captura do som de um programa |
| `crates/stapes-win` | O resto do Windows: ícone, pipes, instância única, o que está em primeiro plano |
| `crates/stapes-engine` | O motor, que junta tudo |
| `apps/ui` | A interface: as janelas em Tauri 2 (`src-tauri`) e as telas em Svelte 5 (`src`) |
| `packages/design-tokens` | As cores, medidas e tempos do design system, gerados de um arquivo só |
| `packages/ui-kit` | O CSS dos componentes: teclas, faders, luzes |
| `installer` | O instalador, no Inno Setup |
| `tools` | A cena de "Seu volume", as licenças de terceiros e as notas de cada versão |

## Princípios

1. **As regras não sabem onde rodam.** O `stapes-core` recebe fatos ("o jogo abriu o áudio", "a medição deu −12,4 LUFS", "passaram 66 ms") e responde com o ganho que o jogo deve ter. Toda regra do produto é testada em milissegundos, sem abrir um jogo ([0004](adr/0004-nucleo-funcional.md)).
2. **As dependências apontam para dentro.** Quem fala com o Windows, a Steam ou o disco depende das regras, nunca o contrário.
3. **Os tipos não deixam misturar.** `Lufs` e `Decibels` são tipos diferentes, e a única forma de tirar um ganho de dois volumes medidos é subtrair um do outro. Um ajuste fora da faixa não existe.
4. **Eventos, e não vigilância.** Sem jogo aberto, o motor dorme até o Windows ou a interface chamar. Com um aberto, ele confere uma vez por segundo se o jogo fechou.
5. **Cada regra mora num lugar só.** As telas usam as de `apps/ui/src/lib`, que espelham as do núcleo, e um teste lê os limites do núcleo para as duas não se separarem.
6. **O motor nunca espera pela interface.** Uma janela travada não atrasa a proteção de um jogo.

## Um jogo abre

```mermaid
sequenceDiagram
    participant W as Áudio do Windows
    participant R as Caminho rápido
    participant O as Orquestrador
    participant M as Medição
    W->>R: um programa abriu um áudio
    R->>R: de qual jogo é? qual o volume dele?
    R->>W: aplica o volume (cerca de 0,3 ms depois)
    R->>O: entrega a sessão
    O->>O: grava no diário e avisa a interface
    opt ainda não foi medido
        O->>M: ouça este jogo
        M->>O: 20 s de som de verdade deram −12,4 LUFS
        O->>W: leva o volume até o certo, em 3 s
    end
    W->>O: o jogo fechou
    O->>W: devolve o volume do jogador
```

- Um jogo que o Stapes nunca ouviu abre 12 dB mais baixo até ser medido. O jogador escolhe quanto, em Ajustes.
- O diário vai para o disco logo depois do primeiro volume, e não antes. Gravar custaria mais do que a decisão inteira.
- O que se ouve num launcher, ou só num menu muito baixo, vale até o jogo fechar. Da próxima vez ele abre protegido e é medido de novo.
- Quando alguém mexe no volume do jogo, o motor sabe quem foi. Se foi o jogador, o controle fica onde ele deixou. Se foi o próprio jogo, o ganho do Stapes volta por cima ([0011](adr/0011-quem-mexeu-no-volume.md), [0013](adr/0013-mixers-que-nao-assinam.md)).
- Um programa que toca em modo exclusivo passa por fora do mixer do Windows, e o Stapes não tem como baixá-lo.

## Dentro do motor

| Módulo | O que faz |
| --- | --- |
| `fast_path`, `knowledge` | Reconhecem o jogo e aplicam o primeiro volume, com o que já está na memória |
| `orchestrator` | É dono de todas as sessões: os jogos (`sessions`), o que está sendo ouvido (`listening`), o que o jogador muda (`choices`) e o que as janelas pedem e veem (`interface`) |
| `tracked`, `slider`, `mixers`, `ceiling` | Uma sessão aberta, quem mexeu no controle dela e o volume do jogador, que o Stapes nunca ultrapassa |
| `listener`, `measure`, `live_meter` | Ouvem um jogo, com uma captura só, para medi-lo e para mostrar o som dele ao vivo |
| `outputs` | As saídas de áudio, que vão e voltam |
| `records`, `settings` | O que precisa valer agora e na próxima vez: memória e banco juntos |
| `library`, `view`, `artwork` | O que a interface recebe pronto para desenhar |
| `ipc` | Os dois pipes e a fila de mensagens |
| `steam`, `autostart`, `shell`, `logging`, `args` | Os arquivos da Steam, o início com o Windows, o ícone e a interface, o log e a linha de comando |

Cada thread tem um dono e um motivo:

- **A de notificação, do Windows**, decide e aplica o primeiro volume, sem rede. Ela só lê o disco por um jogo instalado depois que o motor leu a biblioteca, cujo manifesto é lido ali.
- **A do orquestrador** é a única que mexe no estado das sessões, então as regras não precisam de locks. Ela não espera pelas outras. Se algo a segura mesmo assim, o volume que desliza continua de onde estava, e nada pula para cima.
- **Uma por jogo ouvido**, enquanto ele é medido ou uma janela mostra o som dele. A medição e o medidor ao vivo dividem a mesma captura, porque uma segunda custaria o mesmo de novo. Ela acorda a cada pedaço de 10 ms que o Windows entrega, porque ele guarda só os últimos 30 ms. Quando ninguém mais ouve o jogo, ela o solta sozinha, e a próxima captura dele espera por isso.
- **As dos pipes e a do ícone**, que só esperam.

Elas conversam por canais da biblioteca padrão. O motor não tem runtime assíncrono.

## A interface

Cada janela é criada quando é usada, e o programa inteiro fecha depois de 10 minutos sem uso.

| Situação | O que acontece |
| --- | --- |
| Clique no ícone, com a interface fechada | O motor a inicia, e o painel aparece em cerca de meio segundo |
| Clique no ícone, com ela aberta há pouco | O painel aparece na hora |
| O jogador sai pelo ícone | O motor devolve os volumes e fecha a interface junto |
| O motor caiu | A interface fecha sozinha em uns 5 s |
| O motor é de outra versão, no meio de uma atualização | A janela diz isso em vez de mostrar números errados |
| A interface travou | O motor a desconecta e continua protegendo os jogos |

Dentro de `apps/ui/src`:

| Pasta | O que tem |
| --- | --- |
| `windows` | O que cada janela nativa mostra |
| `views` | As telas: painel, aviso, janela principal e a apresentação da primeira vez |
| `lib/components` | O que se repete entre as telas |
| `lib` | As regras e os textos, sem tela: volume, estados, filtros, a ligação com o motor |
| `dev` | A biblioteca de exemplo, para ver as telas no navegador |

O motor cumprimenta a interface assim que ela conecta. Cada janela responde quando já está ouvindo, e só então recebe o estado inteiro ([0006](adr/0006-ipc-pipe-json.md)). Os erros das duas partes vão para o mesmo log, em `%LOCALAPPDATA%\Stapes\logs\engine.log`.
