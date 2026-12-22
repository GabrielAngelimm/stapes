# Mudanças

O formato segue o [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/), e as versões, o [SemVer](https://semver.org/lang/pt-BR/).

## [1.0.0] - 2026-12-21

Primeira versão. Substitui a que saiu com o mesmo número em 2026-12-20. Se você já a tem, baixe esta e instale por cima: os volumes medidos e os ajustes ficam.

- Baixa o jogo alto demais antes do primeiro som, só com o mixer de volume do Windows.
- Protege também o jogo que ainda não conhece. Ele abre mais baixo, é medido enquanto toca e vai aos poucos para o volume certo.
- Se o próprio jogo muda o volume dele no mixer, põe de volta embaixo da proteção, mesmo antes do primeiro som.
- Reconhece sozinho os jogos da Steam, com o nome e a capa de cada um.
- Fica ao lado do relógio. O painel mostra o jogo aberto, o som dele ao vivo e o quanto o Stapes baixa.
- Tem uma biblioteca com o volume de cada jogo. Dá para ajustar, medir de novo, deixar um jogo como está ou dizer que aquilo não é um jogo.
- Na primeira vez que abre, mostra em quatro passos o que faz e pede o seu volume.
- Deixa escolher o volume máximo ouvindo uma cena de jogo, e o quanto proteger na primeira vez que um jogo abre.
- Devolve o volume de cada jogo quando ele fecha e quando o Stapes sai.
- Guarda tudo neste computador, sem conta e sem internet.
- Vem num instalador que não pede administrador, para o Windows 11.

O que mudou desde 2026-12-20:

### Novo

- O painel leva direto à página de um jogo recente e ao seu volume.
- A janela principal volta do tamanho e no lugar em que foi deixada. Maximizada, usa a largura toda.
- `Ctrl+F` busca um jogo na biblioteca.
- Quando uma medição termina, o volume do jogo aparece chegando ao lugar dele.
- O ícone ao lado do relógio diz qual jogo está protegido, e abre o painel também pelo teclado.
- Ajustes tem um caminho para relatar um problema.

### Melhor

- Protege na hora mesmo quando o jogo carrega com o processador todo ocupado.
- Continua rápido com centenas de jogos na biblioteca.
- As janelas crescem junto com o "Tamanho do texto" do Windows, e a arte de um jogo aparece inteira em qualquer tamanho.
- Com um leitor de tela, cada volume é lido uma vez só. Pelo teclado, o foco nunca se perde.
- Os textos sobre cores ficaram mais fáceis de ler no tema escuro.

### Corrigido

- Um jogo baixado enquanto era medido podia parecer bem mais alto do que é.
- Se você mexesse no mixer enquanto o volume deslizava, ele continuava andando. Agora fica onde você deixou.
- Um jogo com um nome parecido com o de um programa auxiliar, como Crash Bandicoot, era medido de novo a cada abertura.
- Desligar o Stapes no Gerenciador de Tarefas não aparecia em Ajustes, e ligá-lo de novo por ali não fazia nada.
- O painel e o aviso não tiram mais o teclado de um jogo que está abrindo.
- Com o jogo em silêncio, o medidor ainda acendia uma luz.
