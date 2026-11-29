# 0006. Comunicar motor e interface por named pipe com JSON por linha

- Status: Aceito
- Data: 2026-11-29

## Contexto

Os dois processos ([ADR 0001](0001-dois-processos.md)) trocam poucas mensagens: um retrato do estado, mudanças de sessão, comandos do jogador e quadros do medidor a 15 por segundo enquanto o painel está aberto.

## Decisão

Named pipe local `\\.\pipe\stapes-engine`, restrito à sessão do usuário. Uma mensagem JSON por linha, com os tipos de `stapes-ipc`. Os dois lados mandam `Hello` com `PROTOCOL_VERSION` ao conectar.

## Alternativas consideradas

- **HTTP local ou WebSocket**: abre uma porta de rede, pede regra de firewall e é mais fácil de ser abusado por outro programa.
- **Formato binário (bincode, protobuf)**: mais rápido, mas o volume de mensagens é pequeno e o JSON deixa o tráfego legível nos logs.

## Consequências

- Nenhuma porta de rede aberta.
- Mensagens legíveis para depurar.
- Uma mudança incompatível exige subir `PROTOCOL_VERSION`; o lado desatualizado pede atualização em vez de falhar em silêncio.
