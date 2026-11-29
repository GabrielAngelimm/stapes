# 0002. Escrever o motor em Rust com `windows-rs`

- Status: Aceito
- Data: 2026-11-29

## Contexto

O motor chama APIs COM do Windows (WASAPI, MMDevice), roda o dia todo e processa áudio em tempo real para medir loudness. Precisa de pouca memória, nenhuma pausa de coletor de lixo e nenhum runtime para instalar.

## Decisão

Rust estável, com o crate oficial da Microsoft `windows` para as APIs do sistema. Runtime de C++ embutido (`crt-static`), binário com LTO e `panic = "abort"`.

## Alternativas consideradas

- **C# / .NET 9 com NativeAOT**: ótimo acesso ao Windows, mas a memória base fica em 30 a 60 MB e o coletor de lixo introduz pausas na thread de medição.
- **C++**: mesmo desempenho, mas sem as garantias de memória e de concorrência que o compilador do Rust dá, num processo que lida com callbacks de várias threads do sistema.

## Consequências

- Executável único, sem dependências, de cerca de 3 a 6 MB.
- `unsafe` fica isolado no `stapes-audio-win`; todos os outros crates proíbem `unsafe` (`unsafe_code = "forbid"`).
- A interface (Tauri) também é Rust por baixo, então os tipos compartilhados (`stapes-ipc`) servem aos dois lados.
