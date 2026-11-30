# Registros de decisão (ADR)

Cada decisão de arquitetura que é cara de desfazer ganha um registro curto: o contexto, a decisão, as alternativas e o que ela custa. Um ADR aceito não é editado; se a decisão mudar, um novo ADR o substitui e o antigo passa a "Substituído por".

| # | Decisão | Status |
| --- | --- | --- |
| [0001](0001-dois-processos.md) | Motor e interface em processos separados | Aceito |
| [0002](0002-motor-em-rust.md) | Motor em Rust com `windows-rs` | Aceito |
| [0003](0003-interface-tauri-svelte.md) | Interface em Tauri 2 + Svelte 5 | Aceito |
| [0004](0004-nucleo-funcional.md) | Núcleo funcional, casca imperativa | Aceito |
| [0005](0005-banco-local-e-diario.md) | SQLite local e diário de volumes | Aceito |
| [0006](0006-ipc-pipe-json.md) | IPC por named pipe com JSON por linha | Aceito |
| [0007](0007-banco-da-comunidade.md) | Banco da comunidade em Cloudflare Workers + D1 | Aceito |
| [0008](0008-sem-injecao.md) | Nenhuma injeção, só APIs públicas de áudio | Aceito |
| [0009](0009-decisao-na-thread-do-windows.md) | Decidir o primeiro volume na thread de notificação do Windows | Aceito |

Modelo para um novo registro: [`template.md`](template.md).
