# 0009. Decidir o primeiro volume na thread de notificação do Windows

- Situação: Aceita
- Data: 2026-11-29

## Contexto

O volume precisa estar aplicado antes do primeiro som. O Windows avisa que uma sessão de áudio abriu (`OnSessionCreated`) numa thread dele. Passar o aviso para outra thread e só então decidir soma um tempo que não controlamos. No pior caso medido, um programa tocou 8 ms depois de abrir a sessão ([teste](../pesquisa/primeiro-som.md)).

## Decisão

O caminho rápido (`crates/stapes-engine/src/fast_path.rs`) roda dentro do aviso do Windows:

1. Descobre o executável da sessão.
2. Reconhece o jogo e lê o que se sabe dele numa cópia em memória (`Knowledge`), sem banco e sem rede.
3. Pergunta o ganho às regras e o aplica.
4. Entrega a sessão ao orquestrador, que grava no diário e cuida do resto.

O orquestrador mantém a cópia em memória igual ao banco.

## Alternativas

- **Mandar tudo para o orquestrador decidir.** É mais simples, mas soma a troca de thread no ponto que define o produto.
- **Ler o SQLite dentro do aviso.** Uma leitura de disco ou uma trava do banco seguraria a thread do Windows.

## Consequências

- O volume fica pronto cerca de 0,3 ms depois do aviso.
- O volume do jogador vai para o diário alguns milissegundos depois do primeiro ganho. Se o motor parar exatamente nesse intervalo, aquele volume se perde. Gravar antes custaria mais do que a decisão inteira.
- `Knowledge` tem uma trava, dividida só com o orquestrador, que a segura por instantes.
