# Padrões de engenharia

## Linguagem

- Código, nomes, comentários de código e mensagens de log em inglês.
- Documentação do projeto (`docs/`, ADRs, README) em português.
- Textos da interface em português do Brasil primeiro, com inglês para a Steam. Seguem a voz do design system: frases curtas, estados em vez de primeira pessoa, números com vírgula decimal e sinal tipográfico de menos.

## Rust

- Formatação: `cargo fmt`. Sem discussão de estilo em revisão.
- Lints: `clippy` em modo `pedantic`, com avisos tratados como erro no CI (`-D warnings`). Configuração em `Cargo.toml` (`[workspace.lints]`).
- `unsafe` proibido em todo o workspace (`unsafe_code = "forbid"`), menos nos dois crates que falam com o Windows: `stapes-audio-win` (COM) e `stapes-win` (Win32). Ali, cada bloco `unsafe` leva um comentário `// SAFETY:` explicando por que ele é correto.
- Nada de `unwrap()`, `expect()` ou `panic!` fora de testes. Erros têm tipo próprio por crate (`thiserror`), com mensagens que dizem o que houve.
- Todo item público é documentado (`missing_docs`). A primeira frase diz o que ele é.
- Tipos para unidades (`Lufs`, `Decibels`) e para valores com faixa (`Reference`, `Adjustment`). Nunca um `f32` solto atravessando uma fronteira de módulo.
- Dependências novas entram em `[workspace.dependencies]`, com versão, e são aprovadas por `cargo deny` (licenças e vulnerabilidades).

## Arquitetura no código

- `stapes-core` não depende de nenhum outro crate do projeto nem de sistema operacional.
- Adaptadores dependem do núcleo, nunca o contrário.
- Uma regra de produto mora em um lugar só. Na interface, os limites e as regras de volume ficam em `apps/ui/src/lib`, espelhando o núcleo, nunca repetidos em cada tela.
- O motor nunca espera pela interface: uma janela travada não pode atrasar a proteção de um jogo.
- Um crate tem uma responsabilidade. Se o nome precisa de "e", são dois crates.
- Nada de pasta vazia, código morto ou `TODO` sem issue. Uma peça entra no repositório quando a fase dela começa.

## Testes

| Camada | O que testa | Ferramenta |
| --- | --- | --- |
| Unidade | Regras do núcleo, parsers, conversões, migrações do banco, textos e regras da interface | `cargo test` e Vitest |
| Invariante | O ganho nunca passa de 0 dB nem deixa um jogo mudo, em toda a faixa de ajustes | `cargo test` no `stapes-core`, varrendo todas as combinações |
| Ponta a ponta, mudo | O motor de verdade contra um programa tocando silêncio: escudo, devolução do volume, motor morto no meio | À mão antes de cada versão; vira ferramenta do repositório na [etapa 4 do roteiro](roadmap.md#próximos-passos) |
| App real | Janelas nativas, reconexão, janela que fecha sem avisar, consumo | À mão, pela depuração remota da WebView2 |

Testes nunca tocam som sem o OK explícito de quem está no PC.

Cada correção de bug começa com um teste que falha.

## Git

- `main` sempre compila e passa no CI.
- Commits no formato Conventional Commits, um assunto por commit: `feat(core): add blind shield ramp`.
- Até o beta, com uma pessoa só no projeto, os commits vão direto para a `main`, depois de formatação, lints e testes passarem no PC.
- A partir do beta, trabalho novo vai em branch (`feat/…`, `fix/…`, `docs/…`, `chore/…`) e entra por PR pequeno, com o porquê e como foi testado.
- Versões por tag `vX.Y.Z` (SemVer). Na fase 5, a tag passa a disparar o build de release.

## Segurança e privacidade

- Nenhum segredo no repositório. Chaves de assinatura e de API ficam nos secrets do GitHub.
- Nenhuma telemetria por padrão. Relatório de erro e envio para a comunidade são opt-in, com texto claro na primeira execução.
- Nenhum dado pessoal sai do PC: nem nome de usuário, nem caminho de pasta, nem lista de jogos.
