# Registros de decisão

Cada decisão de arquitetura que é cara de desfazer tem um registro curto: o contexto, o que foi decidido, as alternativas e o que ela custa. Quando uma decisão muda, um registro novo a revisa, e o antigo aponta para ele.

| # | Decisão | Situação |
| --- | --- | --- |
| [0001](0001-dois-processos.md) | Separar motor e interface em dois processos | Aceita |
| [0002](0002-motor-em-rust.md) | Escrever o motor em Rust | Aceita |
| [0003](0003-interface-tauri-svelte.md) | Construir a interface com Tauri 2 e Svelte 5 | Aceita |
| [0004](0004-nucleo-funcional.md) | Manter as regras longe do Windows | Aceita, revista pela 0011 |
| [0005](0005-banco-local-e-diario.md) | Guardar tudo num SQLite local, com um diário de volumes | Aceita, revista pela 0010 |
| [0006](0006-ipc-pipe-json.md) | Ligar motor e interface por named pipes, com JSON por linha | Aceita |
| [0007](0007-banco-da-comunidade.md) | Receber volumes medidos por outros jogadores | Adiada |
| [0008](0008-sem-injecao.md) | Usar só as APIs públicas de áudio do Windows | Aceita |
| [0009](0009-decisao-na-thread-do-windows.md) | Decidir o primeiro volume na thread de notificação do Windows | Aceita |
| [0010](0010-devolver-o-volume-ao-fechar.md) | Devolver o volume quando o jogo fecha | Aceita, revista pela 0011 |
| [0011](0011-quem-mexeu-no-volume.md) | Saber quem mexeu no volume | Aceita, revista pela 0013 e pela 0015 |
| [0012](0012-uma-regra-e-um-numero.md) | Ter uma regra e um número de 0 a 100 | Aceita |
| [0013](0013-mixers-que-nao-assinam.md) | Reconhecer os mixers que não assinam | Aceita |
| [0014](0014-ler-a-captura-a-cada-pedaco.md) | Ler a captura a cada pedaço que o Windows entrega | Aceita |
| [0015](0015-ler-o-controle-de-um-jogo-que-abriu.md) | Ler o controle de um jogo que acabou de abrir | Aceita |
| [0016](0016-so-o-windows-11.md) | Rodar só no Windows 11 | Aceita |
| [0017](0017-o-motor-passa-na-frente.md) | Passar na frente dos programas ocupados | Aceita |

Para um registro novo, copie o [modelo](template.md).
