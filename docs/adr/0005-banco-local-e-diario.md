# 0005. Guardar tudo num SQLite local, com um diário de volumes

- Situação: Aceita. A [0010](0010-devolver-o-volume-ao-fechar.md) revisa quando o volume volta e qual deles vale como o do jogador
- Data: 2026-11-29

## Contexto

O Windows guarda o volume de cada programa no mixer. Se o Stapes baixar um jogo para 5% e travar, o jogo fica em 5% para sempre. Também é preciso lembrar o volume medido de cada jogo e as escolhas do jogador.

## Decisão

Um arquivo SQLite em `%LOCALAPPDATA%\Stapes\stapes.db`, com migrações numeradas e modo WAL.

Um **diário de volumes** guarda o volume que cada jogo tinha antes do Stapes. Se o motor parar no meio de uma partida, é por ele que o volume volta ao lugar.

O volume do jogador também é o teto. O ganho do Stapes vale em cima dele: um jogo deixado em 50% no mixer e baixado em 6 dB toca a 25%, e um jogo que não precisa de nada fica nos 50%, nunca em 100%. O motor mantém uma cópia do diário na memória, porque o caminho rápido não lê o banco.

## Alternativas

- **Arquivos JSON.** Sem transações, um travamento no meio da escrita corrompe o arquivo.
- **Registro do Windows.** É difícil de migrar e de inspecionar.

## Consequências

- Depois de um travamento ou de um desligamento forçado, o volume de cada jogo volta ao lugar.
- Um banco de uma versão antiga é atualizado ao abrir. Um danificado é guardado à parte, e o Stapes recomeça com um novo.
