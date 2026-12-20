# 0002. Escrever o motor em Rust

- Situação: Aceita
- Data: 2026-11-29

## Contexto

O motor chama APIs COM do Windows, roda o dia todo e processa áudio em tempo real para medir um jogo. Precisa de pouca memória, de nenhuma pausa e de nada para o jogador instalar antes.

## Decisão

Rust estável, com o crate `windows`, o oficial da Microsoft, para as APIs do sistema. O runtime de C++ vai embutido (`crt-static`), e a versão final usa LTO.

## Alternativas

- **C# com NativeAOT.** Acessa bem o Windows, mas começa em 30 a 60 MB, e o coletor de lixo pausa a thread que ouve o jogo.
- **C++.** Tem o mesmo desempenho, sem as garantias de memória e de concorrência do compilador, num programa que recebe chamadas de várias threads do sistema.

## Consequências

- Um executável pequeno, sem dependências.
- `unsafe` só existe em `stapes-audio-win` e `stapes-win`, que escondem as chamadas do Windows. Nos outros crates o compilador não deixa.
- A parte nativa da interface também é Rust, então os tipos das mensagens servem aos dois lados.
