# 0009. Decidir o primeiro volume na própria thread de notificação do Windows

- Status: Aceito
- Data: 2026-11-29

## Contexto

A promessa do produto depende de aplicar o volume antes do primeiro som. O Windows avisa que uma sessão abriu (`OnSessionCreated`) numa thread própria. Passar esse aviso para outra thread por um canal e só então decidir acrescenta tempo de agendamento que não controlamos. Na fase 0, um app sintético tocou o primeiro som 8 ms depois de abrir a sessão ([relatório](../research/fase-0.md)).

## Decisão

O caminho rápido (`stapes-engine/src/fast_path.rs`) roda dentro da notificação do Windows e:

1. descobre o executável da sessão (`PROCESS_QUERY_LIMITED_INFORMATION`);
2. reconhece o jogo e lê o perfil numa cópia **em memória** (`Knowledge`), sem banco e sem rede;
3. chama o núcleo puro (`Session::start`) e aplica na hora o primeiro `SetGain`;
4. entrega a sessão e os efeitos restantes ao orquestrador, que grava o volume original no diário e cuida do resto.

O orquestrador mantém a cópia em memória sincronizada com o banco.

## Alternativas consideradas

- **Mandar tudo para o orquestrador decidir**: mais simples, mas soma a latência de troca de thread exatamente no ponto que define o produto.
- **Consultar o SQLite dentro da notificação**: funciona, mas uma leitura de disco ou um lock do banco poderia segurar a thread do Windows.

## Consequências

- O volume é aplicado em cerca de 0,3 ms depois do aviso do Windows (fase 0 e teste de ponta a ponta da fase 1).
- O volume original vai para o diário alguns milissegundos depois de o primeiro ganho ser aplicado. Se o motor travar exatamente nesse intervalo, o original daquela sessão se perde. A janela é aceita: o diário mantém o primeiro original registrado, e um travamento nesse instante é raríssimo.
- `Knowledge` fica atrás de um `Mutex` usado só por essa thread e pelo orquestrador, sem disputa na prática.
