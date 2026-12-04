# Arquitetura do Stapes

Este documento descreve como o Stapes é construído e por quê. As decisões que custam caro para desfazer têm um registro próprio em [`docs/adr`](../adr).

## O problema em uma linha

Baixar o som de um jogo alto demais **antes** do primeiro estouro, gastando quase nada do PC enquanto roda em segundo plano.

## Requisitos que moldam tudo

| Requisito | Meta | Consequência na arquitetura |
| --- | --- | --- |
| Agir antes do primeiro som | Volume aplicado no instante em que o jogo abre o áudio | O motor reage a eventos do Windows; nada de verificação periódica |
| Leve em segundo plano | Menos de 0,5% de CPU e 15 MB com a janela fechada | Motor nativo em Rust; a interface só existe quando está aberta |
| Seguro com anti-cheat | Nenhuma injeção, nenhum acesso à memória do jogo | Só APIs públicas de áudio do Windows ([ADR 0008](../adr/0008-sem-injecao.md)) |
| Nada fica preso em 5% | O volume do jogador volta quando o jogo fecha, e mesmo após um travamento | Diário de volumes ([ADR 0005](../adr/0005-banco-local-e-diario.md)) e a regra de quem mexeu no volume ([ADR 0010](../adr/0010-devolver-o-volume-ao-fechar.md) e [0011](../adr/0011-quem-mexeu-no-volume.md)) |
| Interface muito bonita e fluida | A tela final igual ao design system | Interface web (Tauri) que usa o CSS do design system ([ADR 0003](../adr/0003-interface-tauri-svelte.md)) |
| Primeira abertura protegida | Jogo novo já chega com perfil | Banco da comunidade, baixado quando o jogo é instalado ([ADR 0007](../adr/0007-banco-da-comunidade.md)) |

## Visão de contêineres

```
┌──────────────────────────────── PC do jogador ─────────────────────────────────┐
│                                                                                │
│  stapes-engine.exe  (sempre ligado)                                            │
│  ┌──────────────────────────────────────────────────────────────────────────┐  │
│  │ Ícone da bandeja · inicialização com o Windows                           │  │
│  │                                                                          │  │
│  │   Adaptadores (shell imperativo)          Núcleo (stapes-core)           │  │
│  │   ┌───────────────────────────┐  fatos   ┌──────────────────────────┐    │  │
│  │   │ Áudio do Windows (WASAPI) │ ───────► │ Session: máquina de      │    │  │
│  │   │ Steam (registro + VDF)    │          │ estados por jogo         │    │  │
│  │   │ Banco local (SQLite)      │ ◄─────── │ GainPolicy: regras       │    │  │
│  │   │ Bandeja e pipes (Win32)   │  ganho   │ de ganho                 │    │  │
│  │   │ Comunidade (fase 4)       │          └──────────────────────────┘    │  │
│  │   └───────────────────────────┘                                          │  │
│  └──────────────────────────────────────────────────────────────────────────┘  │
│                 ▲  dois named pipes: eventos e comandos (JSON por linha)       │
│                 ▼                                                              │
│  stapes-ui.exe  (Tauri 2 + Svelte, só quando aberta)                           │
│  Painel da bandeja · aviso de abertura · janela principal                      │
└────────────────────────────────────────┬───────────────────────────────────────┘
                                         │ HTTPS, opt-in
                         community-api (Cloudflare Workers + D1)
```

## Princípios

1. **Núcleo funcional, casca imperativa.** O `stapes-core` não conhece Windows, Steam, disco nem rede. Ele recebe fatos ("o jogo abriu o áudio", "a medição terminou em −12,4 LUFS", "passaram 66 ms") e responde com o ganho que cada jogo deve ter. Os adaptadores aplicam o ganho, ouvem o jogo e gravam. Resultado: toda regra do produto é testada em milissegundos, sem abrir um jogo. Ver [ADR 0004](../adr/0004-nucleo-funcional.md).
2. **Dependências apontam para dentro.** Adaptadores dependem do núcleo, nunca o contrário. O núcleo não tem dependência nenhuma.
3. **Tipos que impedem erros.** `Lufs` e `Decibels` são tipos diferentes. A única forma de tirar um ganho de duas leituras de loudness é subtraí-las. `Reference` e `Adjustment` não existem fora da faixa permitida.
4. **Eventos, não varredura.** Sessões novas, mudanças de volume e troca de saída de áudio chegam como notificações do Windows. Sem jogo aberto, o motor dorme até algo acontecer. Com um jogo aberto, confere uma vez por segundo se ele fechou.
5. **O contrato entre processos é versionado.** `stapes-ipc` tem seus próprios tipos de mensagem, separados do domínio, com `PROTOCOL_VERSION`. O núcleo pode mudar sem quebrar a interface.
6. **Um lugar para cada valor de design.** Cores, tipos, espaços e raios vêm de `packages/design-tokens`, gerado do mesmo `tokens.json` do design system publicado.

## Organização do repositório

```
stapes/
├─ crates/                        Rust
│  ├─ stapes-core/                domínio puro: unidades, regras de ganho, sessões
│  ├─ stapes-steam/               leitura de libraryfolders.vdf e appmanifest_*.acf
│  ├─ stapes-ipc/                 mensagens motor ⇄ interface
│  ├─ stapes-audio-win/           WASAPI: sessões, volume, medidor, captura por processo
│  ├─ stapes-loudness/            medição EBU R128 sobre amostras de áudio
│  ├─ stapes-store/               SQLite: perfis, ajustes, diário de volumes
│  ├─ stapes-win/                 Win32: ícone da bandeja, pipes, instância única, "não perturbe"
│  ├─ stapes-engine/              executável: compõe tudo
│  └─ stapes-community/           (fase 4) cliente da API da comunidade
├─ apps/
│  └─ ui/                         Tauri 2 + Svelte 5 + TypeScript
│     ├─ src-tauri/               as janelas e a ligação com o motor
│     └─ src/                     as telas
├─ packages/
│  ├─ design-tokens/              tokens.json → tokens.css + tokens.ts
│  └─ ui-kit/                     CSS dos componentes do design system
├─ services/
│  └─ community-api/              (fase 4) Cloudflare Workers + D1
├─ tools/
│  └─ probe/                      protótipo da fase 0: volume aplicado antes do primeiro som?
└─ docs/
   ├─ architecture/               este documento, desempenho
   ├─ adr/                        registros de decisão
   ├─ engineering.md              padrões de código, testes, commits
   ├─ research/                   resultados dos protótipos
   ├─ roadmap.md                  fases e critérios de pronto
   └─ estimation.md               estimativa em rodadas de agente
```

Os itens marcados com a fase ainda não existem no repositório: entram quando a fase começa, para não haver pasta vazia nem código morto.

Dentro do `stapes-engine`:

| Módulo | O que faz |
| --- | --- |
| `fast_path` | Na thread do Windows, reconhece o jogo e aplica o primeiro volume ([ADR 0009](../adr/0009-decisao-na-thread-do-windows.md)) |
| `knowledge` | O que o caminho rápido precisa saber, em memória: jogos, perfis, regras, volumes |
| `orchestrator` | A thread dona de todas as sessões: o laço, os jogos (`sessions`), o que está sendo ouvido (`listening`) e o que as janelas pedem e veem (`interface`) |
| `tracked`, `slider`, `ceiling` | Uma sessão aberta, quem mexeu no controle dela ([ADR 0011](../adr/0011-quem-mexeu-no-volume.md)) e o volume do jogador, que o Stapes nunca ultrapassa |
| `measure` | Ouvir um jogo para medi-lo, e o medidor ao vivo |
| `ipc` | Os dois pipes e a fila de mensagens para a interface |
| `library`, `view`, `settings` | O que a interface recebe pronto para desenhar |
| `args`, `logging`, `autostart`, `shell`, `steam` | Linha de comando, log, início com o Windows, abrir a interface, arquivos da Steam |

## Fluxo principal: um jogo abre

```
Jogo cria a sessão de áudio ──► IAudioSessionNotification::OnSessionCreated
        │
        │  na thread do Windows, só com dados em memória (≈ 0,3 ms)
        ├─ descobre de quem é o processo (Catalog::owner_of) e o volume do jogador
        ├─ lê o perfil do jogo e as regras (Knowledge)
        └─ Session::start ──► ganho de −8,6 dB ──► ISimpleAudioVolume::SetMasterVolume
        │                                          (antes do primeiro som)
        │  na orquestração
        ├─ grava o diário de volumes, avisa a interface e atualiza o ícone
        │
Sem perfil ──► ganho de −12 dB (escudo) e uma medição por jogo
        ├─ captura só o áudio do processo do jogo, até ouvir 20 s de som de verdade
        └─ Session::on_measured ──► perfil gravado e rampa de 3 s até o ganho final
        │
Alguém mexe no volume ──► IAudioSessionEvents diz quem (ADR 0011)
        ├─ o jogador: o controle fica onde ele deixou
        └─ o próprio jogo: o ganho do Stapes volta na hora por cima
        │
Jogo fecha ──► o volume do jogador volta para o mixer (ADR 0010)
```

O diário vai para o disco logo depois do primeiro volume, não antes: gravar custaria mais do que a decisão inteira, e o volume do jogador continua no mixer até aquele instante.

## Concorrência no motor

- **A thread de notificação do Windows** decide e aplica o primeiro volume, sem tocar em disco nem rede, e passa a sessão adiante por um canal ([ADR 0009](../adr/0009-decisao-na-thread-do-windows.md)).
- **Uma thread de orquestração** é dona de todas as `Session`. Ela recebe eventos do canal, pergunta ao núcleo e aplica o ganho que ele responde. Sem locks no domínio: só uma thread toca o estado.
- **Uma thread por jogo em medição**, que só existe enquanto mede, e uma para o medidor ao vivo, só enquanto uma janela o mostra.
- **A thread da bandeja** atende o ícone e o menu.
- **As threads dos pipes** leem os comandos da interface e escrevem para ela. A escrita passa por uma fila limitada: uma interface travada é desconectada, e o motor nunca espera por ela.

Canais da biblioteca padrão (`std::sync::mpsc`), sem runtime assíncrono no motor: menos memória e comportamento previsível. A interface (Tauri) usa o runtime que já vem com ela.

## Ciclo de vida da interface

| Situação | O que acontece |
| --- | --- |
| Clique no ícone, interface fechada | O motor inicia `stapes-ui.exe`; o painel aparece em cerca de 400 ms |
| Clique no ícone, interface aquecida | O painel aparece na hora (menos de 100 ms) |
| 10 minutos sem uso | A interface fecha e devolve toda a memória |
| O motor reiniciou | A interface se reconecta e pede o estado de novo, em menos de 1 s |
| O motor encerrou | A interface fecha sozinha em 5 s |
| A interface travou | O motor continua protegendo; o próximo clique abre uma nova |

## Desempenho

Os orçamentos e como são medidos estão em [`performance-budget.md`](performance-budget.md).
