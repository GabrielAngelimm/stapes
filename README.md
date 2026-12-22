<div align="center">

<img src="design/brand/svg/stapes-app-icon.svg" width="88" alt="">

# Stapes

**Baixa o som de um jogo alto demais antes do primeiro estouro.**

[![CI](https://github.com/GabrielAngelimm/stapes/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/GabrielAngelimm/stapes/actions/workflows/ci.yml)
[![Som](https://github.com/GabrielAngelimm/stapes/actions/workflows/sound.yml/badge.svg?branch=main)](https://github.com/GabrielAngelimm/stapes/actions/workflows/sound.yml)

[English](README.en.md)

</div>

Alguns jogos abrem no volume máximo, e o susto chega antes da mão no teclado. O Stapes fica ao lado do relógio do Windows e baixa esses jogos antes do primeiro som. Os que já tocam num volume bom ficam como estão.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/biblioteca-escuro.webp">
  <img src="docs/imagens/biblioteca-claro.webp" alt="A biblioteca do Stapes. Rainbow Six Siege está aberto e foi baixado de 59 para 47, que é o volume do jogador.">
</picture>

Stapes é o nome em latim do estribo, o menor osso do corpo. Dentro do ouvido, um músculo preso a ele o segura quando um som é alto demais. O app faz o mesmo com um jogo.

## O que ele faz

- **Um volume para todos os jogos.** Você o escolhe ouvindo uma cena de jogo. Um jogo mais alto é baixado até ele, e um mais baixo fica como está.
- **Protege até o jogo que ele não conhece.** Um jogo novo abre mais baixo, é medido com uns 20 segundos de som e vai aos poucos até o seu volume.
- **Cada jogo do seu jeito.** Na biblioteca, dá para ajustar um jogo só, medi-lo de novo ou desligar a proteção dele.
- **Devolve o que é seu.** Quando o jogo fecha, o volume dele volta ao lugar, mesmo depois de um travamento.
- **Não entra no jogo.** O Stapes mexe só no mixer de volume do Windows e ouve o jogo como um app de gravação. Não injeta código nem lê a memória do jogo.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/painel-medindo-escuro.webp">
    <img src="docs/imagens/painel-medindo-claro.webp" width="400" alt="O painel mede Split Fiction, que começa baixo: 15 de 20 segundos.">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/painel-protegendo-escuro.webp">
    <img src="docs/imagens/painel-protegendo-claro.webp" width="400" alt="O painel protege Split Fiction, baixado de 76 para 47.">
  </picture>
</p>
<p align="center">Um jogo novo começa baixo, é medido e vai até o seu volume.</p>

<details>
<summary>Mais telas</summary>
<br>

A página de um jogo, com o volume só dele:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/jogo-escuro.webp">
  <img src="docs/imagens/jogo-claro.webp" alt="A página de FOR HONOR, baixado de 87 para 47.">
</picture>

"Seu volume", que mostra o que acontece com cada jogo enquanto o controle anda:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/seu-volume-escuro.webp">
  <img src="docs/imagens/seu-volume-claro.webp" alt="Seu volume em 47, com uma linha que cruza a barra de cada jogo.">
</picture>

A apresentação, na primeira vez que o Stapes abre:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/apresentacao-escuro.webp">
  <img src="docs/imagens/apresentacao-claro.webp" alt="A primeira tela da apresentação: com o Stapes, um jogo toca em 50. Sem ele, em 87.">
</picture>

</details>

## Instalar

O Stapes roda no Windows 11, o primeiro Windows de casa em que a Microsoft garante ouvir um jogo separado dos outros ([por quê](docs/adr/0016-so-o-windows-11.md)).

1. Baixe o instalador da [última versão](https://github.com/GabrielAngelimm/stapes/releases/latest).
2. Abra e clique em **Instalar**. Ele não pede administrador.
3. Escolha o seu volume.

O instalador ainda não tem assinatura digital, então o Windows pode avisar que não conhece o programa. Se isso acontecer, clique em **Mais informações** e em **Executar assim mesmo**. O `SHA256SUMS.txt`, na mesma página, serve para conferir o arquivo, e `gh attestation verify <arquivo> --repo GabrielAngelimm/stapes` confirma que o GitHub o gerou deste código.

Para remover, vá em **Configurações > Aplicativos**. Os jogos abertos voltam ao volume de antes.

## Privacidade

Nada sai do seu computador. O Stapes não tem conta nem telemetria, e não usa a internet. Só o instalador usa, quando falta no Windows o WebView2, da Microsoft.

O som de um jogo é ouvido para medir e mostrar o volume dele, e nunca é gravado. Os volumes e as suas escolhas ficam em `%LOCALAPPDATA%\Stapes`, e o tema e o lugar da janela, em `%LOCALAPPDATA%\app.stapes.desktop`.

## O que ele não faz

- Reconhecer jogos de fora da Steam, por enquanto.
- Aumentar um jogo baixo. Ele só abaixa.
- Baixar um jogo que toca em modo exclusivo, porque esse som não passa pelo mixer do Windows.
- Notar que você mudou o volume dentro do jogo. Nesse caso, use **Medir de novo**.

## Por dentro

São dois programas. O **motor**, em Rust, dorme até o Windows avisar que um programa abriu um áudio. Ele decide na própria thread do aviso, com o que já está na memória. A **interface**, em Tauri 2 e Svelte 5, só existe enquanto alguém olha para ela.

Medido no GitHub, numa máquina limpa com o áudio do Windows 11 ([detalhes](docs/desempenho.md)):

| | Medido | Limite |
| --- | --- | --- |
| Do aviso do Windows ao volume baixado | 0,26 a 0,44 ms | 5 ms |
| Motor sem jogo aberto | 0,00% de CPU e 2,4 MB | 0,1% e 10 MB |
| Motor protegendo um jogo | 0,00% de CPU e 5,6 MB | 0,2% e 10 MB |
| Motor medindo um jogo | 0,23% de CPU e 6,0 MB | 1% e 15 MB |
| Interface com o painel aberto | 100 MB | 120 MB |
| Interface 10 minutos sem uso | 0, porque ela fecha | 0 |

As regras de volume não conhecem o Windows, então são testadas em milissegundos, sem abrir um jogo. A cada mudança na `main` e a cada pull request, o GitHub também roda o motor inteiro com jogos de mentira. Depois, roda no mixer de verdade do Windows Server 2025, que tem o áudio do Windows 11, com uma placa de som virtual. O instalador é testado numa máquina limpa antes de cada versão.

| Documento | O que tem |
| --- | --- |
| [Arquitetura](docs/arquitetura.md) | As peças, o que acontece quando um jogo abre e os princípios |
| [Decisões](docs/adr) | Por que cada coisa é como é, e o que ficou de fora |
| [Pesquisa](docs/pesquisa/primeiro-som.md) | Se dá tempo de baixar o volume antes do primeiro som |
| [Desempenho](docs/desempenho.md) | Os limites, as medidas e como medir |
| [Desenvolvimento](docs/desenvolvimento.md) | Preparar o computador, rodar, testar e publicar |
| [Roteiro](docs/roteiro.md) | O que falta e o que pode vir |
| [Mudanças](CHANGELOG.md) | O que mudou em cada versão |

## Compilar

Com o [Rust, o Node e as ferramentas do Visual Studio](docs/desenvolvimento.md#o-que-instalar) instalados:

```powershell
npm ci
npm run ui:build
cargo build --release -p stapes-engine -p stapes-ui
.\target\release\stapes-engine.exe
```

## Licença

Proprietário, com todos os direitos reservados. Veja [LICENSE](LICENSE). Para relatar uma falha de segurança, veja [SECURITY.md](SECURITY.md).

Os nomes e as capas dos jogos nas imagens pertencem aos seus donos, e os volumes são só exemplos.
