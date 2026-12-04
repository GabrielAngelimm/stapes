# Stapes

**Mais rápido que o seu reflexo.** Abra o jogo sem levar susto.

Stapes é um app de bandeja do Windows que baixa o som de um jogo alto demais antes do primeiro estouro. Por padrão, ele só mexe nos jogos que abrem bem acima do volume que é confortável para você; se quiser, deixa todos no mesmo volume. Nunca aumenta nada.

Ele não toca no jogo: usa só o mixer de volume do Windows, sem injetar código nem ler a memória de ninguém.

- Identidade visual e design system: [Stapes, o design system](https://claude.ai/artifact/C4TYJ7BkeMNzJfkwMUjq62)
- Arquitetura: [`docs/architecture/overview.md`](docs/architecture/overview.md)
- Decisões: [`docs/adr`](docs/adr)
- Roteiro: [`docs/roadmap.md`](docs/roadmap.md)
- Estimativa: [`docs/estimation.md`](docs/estimation.md)
- Padrões de engenharia: [`docs/engineering.md`](docs/engineering.md)

## Estrutura

| Pasta | O que tem |
| --- | --- |
| `crates/stapes-core` | Domínio puro: unidades de áudio, regras de ganho, ciclo de vida de cada sessão |
| `crates/stapes-steam` | Leitura dos arquivos da Steam e descoberta de qual jogo é dono de um executável |
| `crates/stapes-ipc` | Mensagens entre o motor e a interface |
| `crates/stapes-audio-win` | Áudio do Windows: sessões do mixer, volume e captura por processo |
| `crates/stapes-loudness` | Medição de loudness EBU R128 |
| `crates/stapes-store` | Banco local SQLite: perfis, ajustes, diário de volumes |
| `crates/stapes-win` | O resto do Windows: ícone da bandeja, pipes, instância única, "não perturbe" |
| `crates/stapes-engine` | O motor: reconhece jogos, aplica o volume, mede e devolve |
| `apps/ui` | A interface: painel da bandeja, aviso de abertura e janela principal (Tauri 2 + Svelte 5) |
| `tools/probe` | Protótipo da fase 0: mede se o volume chega antes do primeiro som |
| `tools/scene` | Gera a cena que o jogador ouve para escolher "Seu volume" (Python e ffmpeg) |
| `packages/design-tokens` | Tokens do design system convertidos em CSS e TypeScript |
| `packages/ui-kit` | CSS dos componentes: medidor, botões, toggle, estados |
| `docs` | Arquitetura, decisões, roteiro, padrões |

## Requisitos de desenvolvimento

- Windows 11
- Rust (instalado pelo `rustup`; a versão é fixada em `rust-toolchain.toml`)
- Visual Studio 2022 Build Tools com a carga "Desenvolvimento para desktop com C++"
- Node 22 ou mais recente

## Rodar o app

A interface é embutida no `stapes-ui.exe`, então ela é gerada primeiro:

```powershell
npm ci
npm run ui:build
cargo build --release -p stapes-engine -p stapes-ui
.\target\release\stapes-engine.exe
```

O motor fica na bandeja, passa a iniciar com o Windows e abre a interface quando é preciso. "Sair e devolver os volumes", no menu do ícone, encerra os dois.

Para testar sem tocar nos seus jogos nem na sua configuração, aponte o motor para outro programa e outra pasta:

```powershell
cargo run -p stapes-engine -- --no-steam --manage <app.exe> --data-dir <pasta> --verbose
```

## Verificar

O CI roda estes comandos a cada push:

```powershell
npm run ui:check
npm run ui:build
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

`npm run ui:dev` abre as telas no navegador com dados de exemplo (`#main` e `#notice` mostram as outras janelas).

## Licença

Proprietário. Todos os direitos reservados. Ver [`LICENSE`](LICENSE).
