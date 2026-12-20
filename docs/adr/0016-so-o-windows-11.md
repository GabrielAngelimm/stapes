# 0016. Rodar só no Windows 11

- Situação: Aceita
- Data: 2026-12-20

## Contexto

O Stapes mede cada jogo capturando só o som do processo dele ([0008](0008-sem-injecao.md)). O Windows tem essa captura desde o Windows 10 versão 2004, mas a Microsoft só a dá como suportada a partir do build 20348 ([documentação](https://learn.microsoft.com/en-us/windows/win32/api/audioclientactivationparams/ne-audioclientactivationparams-process_loopback_mode)). Nenhum Windows 10 de casa chegou a esse build. O último é o 19045, e o 20348 é o do Windows Server 2022.

Nos testes de som do GitHub, o Server 2022 às vezes passava a entregar só zeros na captura de um jogo que tocava. Daí em diante, qualquer programa que capturasse um jogo novo também ouvia zeros, e o motor não o media. No Server 2025, que tem o áudio do Windows 11, isso não aconteceu.

A Microsoft encerrou o suporte do Windows 10 em outubro de 2025.

## Decisão

**O Stapes roda no Windows 11.** O instalador recusa versões mais antigas, e os testes de som rodam no Windows Server 2025.

## Alternativas

- **Aceitar o Windows 10 e avisar.** O jogo continuaria protegido, mas às vezes não seria medido. E nenhum Windows 10 de casa foi testado.
- **Medir pela saída inteira quando a captura falha.** Mediria junto o Discord, a música e o resto.

## Consequências

- Quem usa Windows 10 não consegue instalar.
- O motor ainda divide uma captura entre a medição e o medidor ao vivo, e a solta antes de abrir outra. O Server 2022 recusava uma segunda, e uma só custa menos.
- Se um Windows 10 de casa passar nos testes de som, esta decisão pode ser revista.
