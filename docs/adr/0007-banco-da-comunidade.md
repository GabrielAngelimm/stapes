# 0007. Hospedar o banco da comunidade em Cloudflare Workers + D1

- Status: Aceito
- Data: 2026-11-29

## Contexto

A promessa do produto é proteger a primeira abertura de um jogo novo. Isso só é possível se alguém já tiver medido o jogo. O serviço recebe medições anônimas e devolve um perfil por jogo. O tráfego é pequeno, a leitura é muito mais frequente que a escrita e os usuários estão no mundo todo.

## Decisão

API em Cloudflare Workers (TypeScript) com banco D1. Perfis lidos pelo ID do jogo na Steam, com cache na borda. Cada envio carrega só o ID do jogo, o loudness do menu e do jogo, a versão do app e um ID de instalação aleatório. O perfil publicado é a mediana das medições, sem os valores fora da curva, e só vale como "da comunidade" a partir de 5 medições.

## Alternativas consideradas

- **Servidor próprio (VPS)**: exige manutenção, atualizações de segurança e escala manual.
- **Supabase / Firebase**: funcionam, mas custam mais por leitura e não têm cache na borda por padrão.

## Consequências

- Custo perto de zero no começo e latência baixa no mundo todo.
- O envio é opt-in. Nenhum dado pessoal é guardado, nem o IP.
- Anti-abuso: limite por ID de instalação, valores fora da faixa física descartados e peso menor para instalações novas.
- Antes do lançamento, o banco é populado com os 200 jogos mais jogados da Steam.
