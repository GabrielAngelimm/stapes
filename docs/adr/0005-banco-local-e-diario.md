# 0005. Usar SQLite local e um diário de volumes

- Status: Aceito. O [0010](0010-devolver-o-volume-ao-fechar.md) revisa quando o volume é devolvido e qual volume vale como o do jogador
- Data: 2026-11-29

## Contexto

O Windows guarda o volume de cada app no mixer. Se o Stapes baixar um jogo para 5% e travar, o jogo fica em 5% para sempre. Também é preciso guardar perfis medidos, ajustes finos, apps ignorados e a cópia local dos perfis da comunidade.

## Decisão

Um arquivo SQLite em `%LOCALAPPDATA%\Stapes\stapes.db`, com migrações versionadas e modo WAL. Antes de mudar o volume de uma sessão, o motor grava o volume original no diário (`volume_journal`). Ao fechar normalmente, restaura e limpa o diário. Ao iniciar, se o diário tem entradas, restaura essas sessões primeiro.

O volume original também é o teto do jogo (revisto em 2026-12-01). O ganho do Stapes vale em cima do volume que o jogador escolheu no mixer: um jogo deixado em 50% e cortado em 6 dB toca a 25%, e um jogo em 0 dB fica nos 50% do jogador, nunca em 100%. Como o Windows guarda o volume que o Stapes aplicou mesmo depois de o jogo fechar, vale o primeiro volume registrado no diário, não o que o mixer mostra na abertura seguinte. O motor mantém uma cópia do diário em memória para o caminho rápido, que não lê o banco.

## Alternativas consideradas

- **Arquivos JSON**: sem transações; um travamento no meio de uma escrita corrompe o arquivo.
- **Registro do Windows**: difícil de migrar e de inspecionar.

## Consequências

- Recuperação garantida após travamento ou desligamento forçado.
- O cache da comunidade permite proteger jogos já na primeira abertura, mesmo sem internet.
