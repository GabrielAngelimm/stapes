# Padrões de engenharia

## Linguagem

- Código, nomes, comentários de código e mensagens de log em inglês.
- Documentação do projeto (`docs/`, ADRs, README) em português.
- Textos da interface em português do Brasil primeiro, com inglês para a Steam. Seguem a voz do design system: frases curtas, estados em vez de primeira pessoa, números com vírgula decimal e sinal tipográfico de menos.

## Rust

- Formatação: `cargo fmt`. Sem discussão de estilo em revisão.
- Lints: `clippy` em modo `pedantic`, com avisos tratados como erro no CI (`-D warnings`). Configuração em `Cargo.toml` (`[workspace.lints]`).
- `unsafe` proibido em todo o workspace (`unsafe_code = "forbid"`). A única exceção será `stapes-audio-win`, que fala com COM. Ali, cada bloco `unsafe` leva um comentário `// SAFETY:` explicando por que ele é correto.
- Nada de `unwrap()`, `expect()` ou `panic!` fora de testes. Erros têm tipo próprio por crate (`thiserror`), com mensagens que dizem o que houve.
- Todo item público é documentado (`missing_docs`). A primeira frase diz o que ele é.
- Tipos para unidades (`Lufs`, `Decibels`) e para valores com faixa (`Reference`, `Adjustment`). Nunca um `f32` solto atravessando uma fronteira de módulo.
- Dependências novas entram em `[workspace.dependencies]`, com versão, e são aprovadas por `cargo deny` (licenças e vulnerabilidades).

## Arquitetura no código

- `stapes-core` não depende de nenhum outro crate do projeto nem de sistema operacional.
- Adaptadores dependem do núcleo, nunca o contrário.
- Um crate tem uma responsabilidade. Se o nome precisa de "e", são dois crates.
- Nada de pasta vazia, código morto ou `TODO` sem issue. Uma peça entra no repositório quando a fase dela começa.

## Testes

| Camada | O que testa | Ferramenta |
| --- | --- | --- |
| Unidade | Regras do núcleo, parsers, conversões | `cargo test` |
| Propriedade | Invariantes do ganho (nunca acima de 0 dB, nunca abaixo do piso) | `proptest` (fase 1) |
| Referência | Medição de loudness contra os arquivos de teste oficiais do EBU | `stapes-loudness` (fase 1) |
| Integração | Motor real contra um gerador de áudio de teste | `tools/probe` e testes do `stapes-engine` |
| Interface | Componentes e telas comparados ao design system | Vitest + Playwright (fase 2) |

Cada correção de bug começa com um teste que falha.

## Git

- `main` sempre compila e passa no CI. Trabalho novo em branch: `feat/…`, `fix/…`, `docs/…`, `chore/…`.
- Commits no formato Conventional Commits: `feat(core): add blind shield ramp`.
- PR pequeno, com descrição do porquê e de como foi testado. Merge com squash.
- Versões por tag `vX.Y.Z` (SemVer). A tag dispara o build de release.

## Segurança e privacidade

- Nenhum segredo no repositório. Chaves de assinatura e de API ficam nos secrets do GitHub.
- Nenhuma telemetria por padrão. Relatório de erro e envio para a comunidade são opt-in, com texto claro na primeira execução.
- Nenhum dado pessoal sai do PC: nem nome de usuário, nem caminho de pasta, nem lista de jogos.
