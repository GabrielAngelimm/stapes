# Arquitetura do Stapes

Este documento descreve como o Stapes é construído e por quê. As decisões que custam caro para desfazer têm um registro próprio em [`docs/adr`](../adr).

## O problema em uma linha

Deixar todos os jogos no mesmo volume e baixar o som de um jogo **antes** do primeiro estouro, gastando quase nada do PC enquanto ele roda em segundo plano.

## Requisitos que moldam tudo

| Requisito | Meta | Consequência na arquitetura |
| --- | --- | --- |
| Agir antes do primeiro som | Volume aplicado no instante em que o jogo abre o áudio | O motor reage a eventos do Windows; nada de verificação periódica |
| Leve em segundo plano | Menos de 0,5% de CPU e 15 MB com a janela fechada | Motor nativo em Rust; a interface só existe quando está aberta |
| Seguro com anti-cheat | Nenhuma injeção, nenhum acesso à memória do jogo | Só APIs públicas de áudio do Windows ([ADR 0008](../adr/0008-sem-injecao.md)) |
| Nada fica preso em 5% | Volume original restaurado mesmo após travamento | Diário de volumes gravado antes de cada mudança ([ADR 0005](../adr/0005-banco-local-e-diario.md)) |
| Interface muito bonita e fluida | A tela final igual ao design system | Interface web (Tauri) que usa o CSS do design system ([ADR 0003](../adr/0003-interface-tauri-svelte.md)) |
| Primeira abertura protegida | Jogo novo já chega com perfil | Banco da comunidade, baixado quando o jogo é instalado ([ADR 0007](../adr/0007-banco-da-comunidade.md)) |

## Visão de contêineres

```
┌──────────────────────────────── PC do jogador ────────────────────────────────┐
│                                                                                │
│  stapes-engine.exe  (sempre ligado)                                            │
│  ┌──────────────────────────────────────────────────────────────────────────┐  │
│  │ Bandeja · atalhos · inicialização com o Windows                         │  │
│  │                                                                          │  │
│  │   Adaptadores (shell imperativo)          Núcleo (stapes-core)           │  │
│  │   ┌───────────────────────────┐  fatos   ┌──────────────────────────┐   │  │
│  │   │ Áudio do Windows (WASAPI) │ ───────► │ Session: máquina de      │   │  │
│  │   │ Steam (registro + VDF)    │          │ estados por jogo         │   │  │
│  │   │ Banco local (SQLite)      │ ◄─────── │ GainPolicy: regras       │   │  │
│  │   │ Comunidade (HTTPS)        │  efeitos │ de ganho                 │   │  │
│  │   │ Servidor IPC (pipe)       │          └──────────────────────────┘   │  │
│  │   └───────────────────────────┘                                          │  │
│  └──────────────────────────────────────────────────────────────────────────┘  │
│                 ▲  named pipe \\.\pipe\stapes-engine (JSON por linha)          │
│                 ▼                                                              │
│  stapes-ui.exe  (Tauri 2 + Svelte, só quando aberta)                           │
│  Painel da bandeja · aviso de abertura · janela principal · primeira execução  │
└────────────────────────────────────────┬───────────────────────────────────────┘
                                         │ HTTPS, opt-in
                         community-api (Cloudflare Workers + D1)
```

## Princípios

1. **Núcleo funcional, casca imperativa.** O `stapes-core` não conhece Windows, Steam, disco nem rede. Ele recebe fatos ("a sessão 12 abriu", "a medição terminou em −12,4 LUFS", "passaram 50 ms") e devolve efeitos (`SetGain`, `StartMeasuring`, `SaveProfile`). Os adaptadores executam os efeitos. Resultado: toda regra do produto é testada em milissegundos, sem abrir um jogo. Ver [ADR 0004](../adr/0004-nucleo-funcional.md).
2. **Dependências apontam para dentro.** Adaptadores dependem do núcleo, nunca o contrário. O núcleo não tem dependências obrigatórias.
3. **Tipos que impedem erros.** `Lufs` e `Decibels` são tipos diferentes. A única forma de tirar um ganho de duas leituras de loudness é subtraí-las. `Reference` e `Adjustment` não existem fora da faixa permitida.
4. **Eventos, não varredura.** Sessões novas, troca de dispositivo e jogo iniciado pela Steam chegam como notificações do Windows. O motor fica parado até algo acontecer.
5. **O contrato entre processos é versionado.** `stapes-ipc` tem seus próprios tipos de mensagem, separados do domínio, com `PROTOCOL_VERSION`. O núcleo pode mudar sem quebrar a interface.
6. **Um lugar para cada valor de design.** Cores, tipos, espaços e raios vêm de `packages/design-tokens`, gerado do mesmo `tokens.json` do design system publicado.

## Organização do repositório

```
stapes/
├─ crates/                        Rust
│  ├─ stapes-core/                domínio puro: unidades, regras de ganho, sessões
│  ├─ stapes-steam/               leitura de libraryfolders.vdf e appmanifest_*.acf
│  ├─ stapes-ipc/                 mensagens motor ⇄ interface
│  ├─ stapes-audio-win/           WASAPI: sessões, volume, medidor (captura por processo na fase 1)
│  ├─ stapes-loudness/            (fase 1) medição EBU R128 sobre amostras de áudio
│  ├─ stapes-store/               (fase 1) SQLite: perfis, ajustes, diário de volumes
│  ├─ stapes-community/           (fase 4) cliente da API da comunidade
│  └─ stapes-engine/              (fase 1) executável: compõe tudo, bandeja, atalhos
├─ apps/
│  └─ ui/                         (fase 2) Tauri 2 + Svelte 5 + TypeScript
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

## Fluxo principal: um jogo abre

```
Steam grava RunningAppID ──► motor carrega o perfil do jogo em memória (antes do áudio existir)
        │
Jogo cria a sessão de áudio ──► IAudioSessionNotification::OnSessionCreated
        │
        ├─ motor resolve o dono do processo (Catalog::owner_of) e o GameId
        ├─ lê perfil local e da comunidade (LoudnessProfile::preferred)
        ├─ grava o volume original no diário (SQLite, síncrono, < 1 ms)
        └─ Session::start ──► Effect::SetGain(−8,6 dB) ──► ISimpleAudioVolume::SetMasterVolume
                                                     (antes do primeiro som)
        │
Sem perfil ──► Effect::SetGain(−12 dB) + StartMeasuring
        ├─ captura só o áudio do processo do jogo, mede LUFS por 20 s
        ├─ Session::on_measured ──► SaveProfile + rampa de 3 s até o ganho final
        └─ envia a medição à comunidade, se o jogador permitiu
```

## Concorrência no motor

- **Uma thread COM (MTA) de áudio** recebe as notificações do Windows. Ela só traduz o evento e o coloca num canal; nunca bloqueia, porque o Windows chama essas funções em threads próprias.
- **Uma thread de orquestração** é dona de todas as `Session`. Ela recebe fatos do canal, chama o núcleo e executa os efeitos. Sem locks no domínio: só uma thread toca o estado.
- **Uma thread de medição por jogo medido**, que só existe enquanto mede. Calcula LUFS e devolve o resultado pelo canal.
- **A thread do IPC** atende a interface e conversa com a orquestração pelo mesmo canal.

Canais `crossbeam-channel`, sem runtime assíncrono no motor: menos memória e comportamento previsível. A interface (Tauri) usa o runtime assíncrono que já vem com ela.

## Ciclo de vida da interface

| Situação | O que acontece |
| --- | --- |
| Clique no ícone, interface fechada | O motor inicia `stapes-ui.exe`; o painel aparece em cerca de 400 ms |
| Clique no ícone, interface aquecida | O painel aparece na hora (menos de 100 ms) |
| 10 minutos sem uso | A interface fecha e devolve toda a memória |
| A interface travou | O motor continua protegendo; o próximo clique abre uma nova |

## Desempenho

Os orçamentos e como são medidos estão em [`performance-budget.md`](performance-budget.md).
