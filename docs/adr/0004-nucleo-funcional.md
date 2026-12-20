# 0004. Manter as regras longe do Windows

- Situação: Aceita. A [0011](0011-quem-mexeu-no-volume.md) troca a lista de efeitos pelo ganho a aplicar
- Data: 2026-11-29

## Contexto

As regras do produto (quanto baixar, como abrir um jogo que nunca foi medido, como deslizar de um volume ao outro) precisam estar certas e ser fáceis de mudar. Testá-las com jogos de verdade é lento e nunca se repete igual.

## Decisão

O `stapes-core` é um núcleo funcional. Ele recebe fatos, com o tempo passado como parâmetro, e devolve o que deve acontecer. Não lê o relógio, não fala com o sistema e não depende de nenhum outro crate. Quem o chama executa a resposta.

## Alternativas

- **Interfaces injetadas no núcleo.** Funciona, mas espalha objetos falsos pelos testes e deixa o núcleo dono de chamadas que podem falhar.

## Consequências

- Os testes das regras rodam em milissegundos e cobrem o que é difícil de repetir com um jogo, como uma medição que chega no meio de um ajuste.
- Uma regra nova é uma função pura, com o teste ao lado.
- Só o motor traduz a resposta para o mixer do Windows.
