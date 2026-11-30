# Fase 0: relatório do protótipo de risco

As cinco perguntas estão em [`docs/roadmap.md`](../roadmap.md). Este relatório é atualizado a cada rodada de testes.

## Pergunta 1: dá tempo de baixar o volume antes do primeiro som?

### Rodada 1 (2026-11-29): som sintético

**Montagem.** O `stapes-probe` aplica −20 dB em toda sessão nova no instante do `OnSessionCreated` e lê o medidor de pico da sessão a cada ~1 ms até o primeiro som. Três processos novos do PowerShell tocam um som do Windows (`Windows Notify System Generic.wav`) logo ao abrir. É o pior caso possível: o app toca no mesmo instante em que abre o áudio.

**Resultado.**

| Sessão | Volume aplicado após a sessão abrir | Primeiro som após a sessão abrir | Protegida |
| --- | --- | --- | --- |
| powershell.exe | 0,28 ms | 14,0 ms | sim |
| powershell.exe | 0,26 ms | 12,7 ms | sim |
| powershell.exe | 0,25 ms | 7,9 ms | sim |

Os 3 volumes foram restaurados ao valor original ao encerrar.

**Leitura.**

- Aplicar o volume custa cerca de 0,3 ms, incluindo descobrir qual executável é dono da sessão. Isso fica 17 vezes abaixo do orçamento de 5 ms.
- Mesmo no pior caso, o primeiro som veio de 30 a 50 vezes depois do volume.
- O medidor de pico vê o áudio quando o Windows o processa, antes de ele chegar ao fone. Por isso o tempo do "primeiro som" medido é conservador: o som audível vem ainda depois.
- A leitura do medidor a cada ~1 ms pode atrasar a detecção do som em até 1 ms. A margem medida é muito maior que isso.

**Pendente.** Repetir com jogos reais (rodada 2), porque eles podem abrir mais de uma sessão, usar processos auxiliares ou recriar a sessão ao trocar de tela.

### Rodada 2: jogos reais

Como rodar:

```powershell
cd "C:\Projetos de Programacao\Desktop\stapes"
cargo run --release -p stapes-probe -- --report docs\research\fase-0-jogos.csv
```

1. Deixe o probe aberto e abra um jogo de cada vez, pela Steam, do zero (feche o jogo antes de abrir o próximo).
2. Vá até o menu principal e espere uns 10 segundos.
3. Feche o jogo e passe para o próximo. Sugestão: Rainbow Six Siege, Arc Raiders, Counter-Strike 2, Valorant, um jogo com Easy Anti-Cheat e mais cinco da sua biblioteca.
4. Aperte Enter no probe. Ele restaura os volumes e grava o CSV.

Critério de pronto: volume aplicado antes do primeiro som em pelo menos 9 de 10 jogos.

Resultado: _a preencher._

## Perguntas 2 a 5

_Ainda não testadas._ A pergunta 3 (anti-cheat) é respondida na mesma rodada 2: anote qualquer aviso, expulsão ou erro do anti-cheat enquanto o probe estiver aberto.
