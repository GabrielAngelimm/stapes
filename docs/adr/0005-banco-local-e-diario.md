# 0005. Usar SQLite local e um diário de volumes

- Status: Aceito
- Data: 2026-11-29

## Contexto

O Windows guarda o volume de cada app no mixer. Se o Stapes baixar um jogo para 5% e travar, o jogo fica em 5% para sempre. Também é preciso guardar perfis medidos, ajustes finos, apps ignorados e a cópia local dos perfis da comunidade.

## Decisão

Um arquivo SQLite em `%LOCALAPPDATA%\Stapes\stapes.db`, com migrações versionadas e modo WAL. Antes de mudar o volume de uma sessão, o motor grava o volume original no diário (`volume_journal`). Ao fechar normalmente, restaura e limpa o diário. Ao iniciar, se o diário tem entradas, restaura essas sessões primeiro.

## Alternativas consideradas

- **Arquivos JSON**: sem transações; um travamento no meio de uma escrita corrompe o arquivo.
- **Registro do Windows**: difícil de migrar e de inspecionar.

## Consequências

- Recuperação garantida após travamento ou desligamento forçado.
- O cache da comunidade permite proteger jogos já na primeira abertura, mesmo sem internet.
