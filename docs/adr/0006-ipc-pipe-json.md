# 0006. Comunicar motor e interface por named pipe com JSON por linha

- Status: Aceito
- Data: 2026-11-29

## Contexto

Os dois processos ([ADR 0001](0001-dois-processos.md)) trocam poucas mensagens: um retrato do estado, mudanças de sessão, comandos do jogador e quadros do medidor a 15 por segundo enquanto o painel está aberto.

## Decisão

Dois named pipes locais de mão única, restritos à sessão do usuário: `\\.\pipe\stapes-engine-events` (motor → interface) e `\\.\pipe\stapes-engine-commands` (interface → motor). Uma mensagem JSON por linha, com os tipos de `stapes-ipc`.

A conversa começa pela interface: cada janela manda `Hello` com `PROTOCOL_VERSION` quando já está ouvindo, e o motor responde com o próprio `Hello`, o retrato completo do estado e, se houver, o aviso de abertura que estava esperando.

_Revisado em 2026-11-30._ A primeira versão mandava o estado no instante em que o pipe conectava. A página da janela ainda estava carregando nesse instante, então o retrato se perdia e o painel abria sem os jogos recentes. Responder ao `Hello` elimina essa corrida.

## Alternativas consideradas

- **HTTP local ou WebSocket**: abre uma porta de rede, pede regra de firewall e é mais fácil de ser abusado por outro programa.
- **Formato binário (bincode, protobuf)**: mais rápido, mas o volume de mensagens é pequeno e o JSON deixa o tráfego legível nos logs.

## Consequências

- Nenhuma porta de rede aberta.
- Mensagens legíveis para depurar.
- Uma mudança incompatível exige subir `PROTOCOL_VERSION`; o lado desatualizado pede atualização em vez de falhar em silêncio.
