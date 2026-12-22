# 0006. Ligar motor e interface por named pipes, com JSON por linha

- Situação: Aceita
- Data: 2026-11-29

## Contexto

Os dois programas ([0001](0001-dois-processos.md)) trocam poucas mensagens: o estado inteiro, os pedidos do jogador e, só enquanto uma janela o mostra, o som do jogo 15 vezes por segundo.

## Decisão

Dois named pipes locais, um em cada direção, com o número da sessão do Windows no nome: `\\.\pipe\stapes-<sessão>-events` e `\\.\pipe\stapes-<sessão>-commands`. Cada pessoa conectada ao computador tem os seus. Cada mensagem é uma linha de JSON, com os tipos de `stapes-ipc`.

O motor cumprimenta assim que a interface conecta, com `Hello` e a versão do protocolo. Cada janela manda o dela quando já está ouvindo, e só então recebe o estado inteiro. Mandar o estado junto com a conexão parecia mais simples, mas a página ainda estava carregando, e o retrato se perdia.

Só programas do próprio usuário, fora de uma sandbox, conseguem abrir os pipes. E a interface confere se quem os serve é o motor instalado ao lado dela, porque o nome de um pipe é de quem o criar primeiro.

## Alternativas

- **HTTP local ou WebSocket.** Abre uma porta de rede, pede uma regra de firewall e é mais fácil de outro programa usar.
- **Um pipe só, nos dois sentidos.** O Windows põe em fila a leitura e a escrita do mesmo pipe, então uma leitura à espera seguraria toda escrita.
- **Um formato binário.** É mais rápido, mas são poucas mensagens, e o JSON se lê no log.

## Consequências

- Nenhuma porta de rede aberta.
- Uma mudança que a versão anterior não entende sobe `PROTOCOL_VERSION`. No meio de uma atualização, uma janela de outra versão diz isso em vez de mostrar números errados, e o motor não faz o que ela pede.
- O motor nunca espera pela interface. As mensagens passam por uma fila com limite, e uma interface que não lê é desconectada.
