# 0007. Receber volumes medidos por outros jogadores

- Situação: Adiada. Nada disso existe no Stapes hoje, que não usa a internet
- Data: 2026-11-29

## Contexto

Um jogo que o Stapes nunca ouviu abre mais baixo até ser medido. Se alguém já tivesse medido aquele jogo, ele abriria no volume certo desde a primeira vez. Um serviço para isso receberia medições anônimas e devolveria um volume por jogo. O tráfego é pequeno, e quase tudo é leitura.

## Decisão

Quando for feito, será uma API em Cloudflare Workers com banco D1, e participar será escolha do jogador. Cada envio leva só o número do jogo na Steam, o volume medido, a versão do app e um identificador aleatório da instalação. O volume publicado é a mediana das medições, sem as que fogem da curva, a partir de cinco.

## Alternativas

- **Servidor próprio.** Pede manutenção, atualizações de segurança e escala à mão.
- **Supabase ou Firebase.** Funcionam, mas cada leitura custa mais, sem cache perto de quem lê.

## Consequências

- A primeira versão sai sem isso: abrir mais baixo e medir já resolve o susto, e um app sem internet é mais simples de confiar.
- Nenhum dado pessoal seria guardado, nem o IP.
- Seria preciso se proteger de abuso: limite por instalação e descarte de valores impossíveis.
