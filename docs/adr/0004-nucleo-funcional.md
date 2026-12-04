# 0004. Núcleo funcional, casca imperativa

- Status: Aceito. O [0011](0011-quem-mexeu-no-volume.md) troca a lista de efeitos pelo ganho a aplicar
- Data: 2026-11-29

## Contexto

As regras do produto (quanto baixar, quando usar o escudo cego, como fazer a rampa, quem ganha entre perfil local e da comunidade) precisam ser corretas e fáceis de mudar. Testá-las com jogos reais é lento e não se repete igual.

## Decisão

`stapes-core` é puro: recebe fatos com o tempo passado como parâmetro (`now: Duration`) e devolve uma lista de `Effect`. Não faz I/O, não lê o relógio e não tem dependências obrigatórias. Os adaptadores executam os efeitos.

## Alternativas consideradas

- **Portas e adaptadores com traits injetadas no núcleo**: funciona, mas espalha mocks pelos testes e deixa o núcleo dono de chamadas que podem falhar.

## Consequências

- Os testes do núcleo rodam em milissegundos e cobrem casos difíceis de reproduzir com jogos (medição atrasada, ajuste durante a rampa).
- O motor ganha um "executor de efeitos": a única peça que traduz `Effect::SetGain` para o mixer.
- Regras novas entram como funções puras, com teste junto.
