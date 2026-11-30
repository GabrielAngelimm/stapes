# Stapes

**Mais rápido que o seu reflexo.** Abra o jogo sem levar susto.

Stapes é um app de bandeja do Windows que deixa todos os jogos no mesmo volume e baixa o som de um jogo antes do primeiro estouro. Ele não toca no jogo: usa só o mixer de volume do Windows, então é seguro com anti-cheat.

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
| `crates/stapes-audio-win` | Áudio do Windows: sessões do mixer, volume e medidor. Único crate com `unsafe` |
| `crates/stapes-loudness` | Medição de loudness EBU R128 |
| `crates/stapes-store` | Banco local SQLite: perfis, ajustes, diário de volumes |
| `crates/stapes-engine` | O motor: reconhece jogos, aplica o volume, mede e restaura |
| `tools/probe` | Protótipo da fase 0: mede se o volume chega antes do primeiro som |
| `packages/design-tokens` | Tokens do design system convertidos em CSS e TypeScript |
| `packages/ui-kit` | CSS dos componentes: medidor, botões, toggle, estados |
| `docs` | Arquitetura, decisões, roteiro, padrões |

## Requisitos de desenvolvimento

- Windows 11
- Rust (instalado pelo `rustup`; a versão é fixada em `rust-toolchain.toml`)
- Visual Studio 2022 Build Tools com a carga "Desenvolvimento para desktop com C++"
- Node 22 ou mais recente

## Rodar o motor

```powershell
cargo run --release -p stapes-engine -- --list-games
cargo run --release -p stapes-engine
```

O motor reconhece os jogos da biblioteca Steam e aplica o volume em cada um. `Ctrl+C` encerra e devolve os volumes originais. Para testar sem tocar nos seus jogos: `--no-steam --manage <app.exe>`.

## Comandos

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
npm run tokens
```

## Licença

Proprietário. Todos os direitos reservados. Ver [`LICENSE`](LICENSE).
