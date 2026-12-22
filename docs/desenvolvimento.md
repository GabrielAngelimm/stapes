# Desenvolvimento

## O que instalar

- Windows 11
- Rust, pelo [rustup](https://rustup.rs). A versão certa vem de `rust-toolchain.toml`
- Visual Studio 2022 Build Tools, com "Desenvolvimento para desktop com C++"
- Node 22 ou mais novo
- Só para gerar o instalador: [Inno Setup 6.7](https://jrsoftware.org/isdl.php)

## Rodar

A interface vai embutida no `stapes-ui.exe`, então ela é gerada primeiro:

```powershell
npm ci
npm run ui:build
cargo build --release -p stapes-engine -p stapes-ui
.\target\release\stapes-engine.exe
```

O motor fica ao lado do relógio e abre a interface quando é preciso. "Sair e devolver os volumes", no menu do ícone, fecha os dois.

Para experimentar sem tocar nos seus jogos nem na sua configuração, aponte o motor para outro programa e outra pasta:

```powershell
cargo run -p stapes-engine -- --no-steam --manage <programa.exe> --data-dir <pasta> --verbose
```

| Opção | O que faz |
| --- | --- |
| `--manage <programa.exe>` | Trata esse programa como um jogo. Pode repetir |
| `--no-steam` | Não lê a biblioteca da Steam |
| `--data-dir <pasta>` | Guarda o banco e o log em outro lugar |
| `--measure-seconds <n>` | Quanto som de verdade uma medição pede (o normal é 20) |
| `--run-for <n>` | Sai sozinho depois de tantos segundos |
| `--no-tray` | Não mostra o ícone |
| `--list-games` | Escreve no log os jogos da Steam que reconhece, e sai |
| `--verbose` | Escreve mais no log |

## Ver as telas sem o motor

```powershell
npm run ui:dev
```

As telas abrem no navegador, em `http://localhost:1420`, com uma biblioteca de exemplo: `#main` é a janela principal, `#notice` é o aviso, e sem nada é o painel. `?cena=` escolhe a situação, como `medindo`, `novo` ou `sem-steam`. A lista está em `apps/ui/src/dev/library.ts`.

## Verificar

O GitHub roda isto a cada mudança na `main` e a cada pull request:

```powershell
npm run ui:check
npm run ui:build
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

| O que é testado | Onde |
| --- | --- |
| As regras de ganho, em toda a faixa de ajustes: nunca aumenta, nunca deixa um jogo mudo | `crates/stapes-core` |
| O motor inteiro, com jogos de mentira: abrir, medir, mexer no volume, fechar, sair. Também em cem noites sorteadas | `crates/stapes-engine/src/orchestrator/tests.rs` |
| A leitura dos arquivos da Steam e as migrações do banco | `crates/stapes-steam`, `crates/stapes-store` |
| A medição, contra sinais de volume conhecido | `crates/stapes-loudness` |
| As regras e os textos das telas, com os limites lidos do código do motor | `apps/ui/src/**/*.test.ts` |
| As mensagens que o motor manda e recebe, contra os tipos das telas | `crates/stapes-ipc/tests/pages.rs` |
| O motor no mixer do Windows, com um programa que toca de verdade, e os [limites](desempenho.md) dele | `crates/stapes-engine/tests/sound` |
| O instalador e as janelas: instalar, abrir, atualizar com o Stapes aberto, medir o painel, aumentar o texto do Windows e desinstalar | `installer/check.ps1`, só no GitHub, que guarda uma foto de cada parte |

O teste das mensagens escreve um exemplo de cada uma em `apps/ui/src/lib/protocol.samples.ts`. Se uma muda no Rust, ele refaz o arquivo e falha uma vez, e o TypeScript aponta o que mudar nas telas.

Os testes com o mixer de verdade precisam de uma saída de áudio e do Stapes fechado, e só rodam quando pedidos. No GitHub, rodam com uma placa de som virtual. Ninguém os ouve, porque o programa toca silêncio, ou um tom de 60 Hz mais de 60 dB abaixo do máximo.

```powershell
cargo build --release -p stapes-audio-win --example fake_game
cargo test --release -p stapes-engine --test sound -- --ignored
```

## Como o código é escrito

- Código, comentários do Rust e logs em inglês. Documentação, textos da interface e comentários das telas em português.
- `unsafe` só em `stapes-audio-win` e `stapes-win`, e cada bloco diz por que é seguro. Nos outros crates o compilador não deixa.
- Nada de `unwrap`, `expect` ou `panic` fora dos testes. Cada crate tem os próprios erros, que dizem o que houve.
- Todo item público é documentado. Um comentário diz por que, e não o que o código já mostra.
- Uma regra do produto mora num lugar só.
- Uma dependência nova se justifica no commit e passa pelo `cargo deny` (licenças e vulnerabilidades).
- Cada correção vem com um teste que falhava antes dela.
- Commits no formato [Conventional Commits](https://www.conventionalcommits.org/pt-br/), em inglês, um assunto em cada.
- Nenhum segredo e nenhum dado pessoal no repositório.

## Publicar uma versão

1. Mude a versão em `Cargo.toml` e escreva a parte dela no `CHANGELOG.md`.
2. Com isso na `main`, rode **Actions > Release > Run workflow**. Ele gera o instalador, testa e o deixa para baixar, com as fotos do teste, sem publicar.
3. Crie a tag, que faz o mesmo e publica a release com o instalador e as notas:

```powershell
git tag v1.0.0
git push origin v1.0.0
```

No seu computador, `.\installer\build.ps1` gera o mesmo instalador em `target\installer`.

## O que é feito à parte

Estes arquivos já estão no repositório. Só é preciso refazê-los quando a fonte deles muda:

| Arquivo | Como refazer |
| --- | --- |
| A cena de "Seu volume" | `python tools/scene/scene.py` (numpy, scipy e ffmpeg) |
| Os desenhos do instalador | `python installer/art.py` (Pillow) |
| A fonte dos desenhos do instalador | A Archivo em peso 640 e largura 112, só com o alfabeto latino, pelo `fontTools` |
| Os ícones e a imagem do link | [`design/brand`](../design/brand) |
| `README.en.md` | É a tradução do `README.md`: mude os dois juntos |
