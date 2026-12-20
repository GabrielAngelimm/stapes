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

#### Rainbow Six Siege (2026-11-29)

Aberto pela Steam, do zero, com Discord e o overlay do Discord ligados. Relatório bruto: [`fase-0-r6.csv`](fase-0-r6.csv).

| Sessão | Volume aplicado | Primeiro som | Protegida |
| --- | --- | --- | --- |
| rainbowsix.exe | 0,39 ms | 20.623 ms | sim |
| svchost.exe | 0,34 ms | 590 ms | sim (não deveria ter sido tocado) |
| discordhookhelper.exe | 0,44 ms | nenhum em 30 s | n/a |
| discordhookhelper64.exe | 0,38 ms | nenhum em 30 s | n/a |

Os 4 volumes foram restaurados ao valor original com o jogo ainda aberto. O jogo seguiu normalmente depois do teste.

**O que aprendemos com o R6**

- **Jogos abrem o áudio muito antes de tocar.** O R6 criou a sessão no começo do carregamento e só emitiu som 20,6 s depois. A folga real é de segundos, não de milissegundos: o caso sintético era o pior caso de verdade.
- **Processos que não são jogos também abrem sessões.** Um `svchost.exe` do Windows e os ajudantes do overlay do Discord (`discordhookhelper.exe`, `discordhookhelper64.exe`) abriram áudio durante a partida. O probe passou a ignorá-los. No motor, a regra é a inversa: ele só age sobre executáveis que o catálogo de jogos reconhece (`Catalog::owner_of`), nunca sobre "tudo menos uma lista".
- **O volume preso é um risco real.** Se o jogo fecha antes de o probe restaurar o volume, o Windows guarda o valor alterado para a próxima abertura. Isso confirma a necessidade do diário de volumes ([ADR 0005](../adr/0005-banco-local-e-diario.md)), que restaura pelo executável e não pela sessão.

#### Resident Evil 5 (2026-11-29), já com o motor da fase 1

Aberto pela Steam com o motor no modo normal. Do log do motor:

| Momento | Evento |
| --- | --- |
| 02:53:30,825 | Sessão de `re5dx9.exe` aberta; escudo cego (−12 dB) aplicado em 0,28 ms |
| 02:54:04 | Medido em −20,1 LUFS (música do menu); perfil salvo; rampa de 3 s até −0,9 dB |

O jogador relatou que o menu abriu sem o estouro de sempre e terminou num volume normal. O probe não estava aberto, então o instante exato do primeiro som não foi registrado.

Observação: com a referência padrão (−21 LUFS), o RE5 só perdeu 0,9 dB. A sensação de "jogo alto" depende da referência de cada jogador, que será escolhida ouvindo um som de teste na primeira execução (fase 3).

#### For Honor (2026-11-30), com o motor e a bandeja

Primeira abertura do jogo com o Stapes. O Ubisoft Connect abre antes e não é tocado, porque não é um jogo da Steam.

| Momento | Evento |
| --- | --- |
| 23:34:43,429 | Sessão de `forhonor.exe` aberta; escudo cego (−12 dB) aplicado em 0,85 ms |
| 23:35:17 | Medido em −27,0 LUFS; perfil salvo |
| 23:36:22 | Segunda sessão de áudio do jogo, já conhecida: 0 dB em 0,30 ms |

O For Honor é mais baixo que a referência: chegar a −21 LUFS pediria +6 dB, e o Stapes nunca passa do volume original do jogo. Ele ficou em 0 dB, e o jogador ouviu o volume normal. Com o DAC FiiO ligado desde o começo, o motor viu uma saída de áudio (`devices=1`); a troca de saída com o motor já rodando segue sem teste.

#### Rainbow Six Siege (2026-12-01), de novo, agora com o motor

O R6 não roda da pasta da Steam: o executável é copiado para `%LOCALAPPDATA%\Ubisoft\r6s\multiexe\RainbowSix.exe`. Na primeira tentativa com o motor o jogo passou sem proteção, porque o catálogo só reconhecia jogos pela pasta. O catálogo agora também reconhece o nome do executável, quando só um jogo instalado tem esse nome e o nome não é genérico (instaladores, desinstaladores, anti-cheat). Na instalação de teste, 17 nomes entraram no índice, lidos em 42 ms.

| Momento | Evento |
| --- | --- |
| 03:01:39,995 | Sessão de `RainbowSix.exe`, rodando de `multiexe`, reconhecida pelo nome; escudo cego (−12 dB) aplicado em 0,39 ms |
| 03:02:13 | Medido em −50,5 LUFS |

A leitura de −50,5 LUFS não é o jogo: os 20 s medidos caíram na tela de carregamento, quase em silêncio. Com essa leitura o Stapes deixou o jogo no volume original e salvou um perfil errado, que nas próximas aberturas tiraria o escudo. A medição passou a contar só os momentos em que o jogo soa acima de −45 LUFS, e desistia depois de 15 janelas sem som suficiente (desde 2026-12-03, [ela não desiste mais](../adr/0011-quem-mexeu-no-volume.md)). O perfil errado foi apagado.

O aviso de abertura não apareceu: o R6 abriu em tela cheia, e é isso que se espera. O motor ainda não registrava o motivo; agora registra.

#### Unravel Two (2026-12-03), primeiro jogo novo com as regras do ADR 0011

| Hora (UTC) | O que aconteceu |
| --- | --- |
| 00:51:17,417 | Sessão de `UnravelTwo.exe` aberta; escudo cego (−12 dB) aplicado em 0,30 ms |
| 00:51:55,640 | Medido em −32,0 LUFS, 38 s depois de abrir, contando só os momentos com som |
| 00:51:58 | Fim da rampa, em 0 dB: o jogo é mais baixo que a referência, e o Stapes só abaixa |
| 00:56:51,112 | Segunda abertura, já conhecida: 0 dB em 0,31 ms |

Placar da pergunta 1: **4 de 4 jogos protegidos** (R6 com o probe e com o motor; RE5, For Honor e Unravel Two com o motor). Faltam 6 jogos para fechar o critério.

### Pergunta 3: anti-cheat

| Jogo | Anti-cheat | Resultado |
| --- | --- | --- |
| Rainbow Six Siege | BattlEye | Nenhum aviso ou expulsão relatado com o probe aberto |

## Pergunta 2: a captura ouve o jogo antes ou depois do volume?

O experimento está pronto em `stapes-probe-loopback`. Ele mede um som estável a 0 dB e a −12 dB e compara. **Ainda não foi rodado**, porque precisa tocar um som audível: só será feito com o OK explícito do jogador, sem fone na cabeça.

Enquanto isso, o motor assume que a captura ouve o jogo **depois** do volume e corrige a leitura pelo ganho aplicado durante a medição (`CAPTURE_HEARS_SESSION_VOLUME` em `stapes-engine/src/measure.rs`). Se o experimento mostrar o contrário, basta trocar essa constante.

Dá para responder também sem som de teste: enquanto um jogo novo sai do escudo de −12 dB e sobe até o ganho final, o volume do próprio jogo, já corrigido, tem que continuar o mesmo. Está na etapa 1 dos [próximos passos](../roadmap.md#próximos-passos).

**Bug encontrado no caminho (2026-11-29).** A primeira versão da captura corrompia o heap (`0xC0000374`). O `windows-rs` libera um `PROPVARIANT` com `PropVariantClear` ao sair do escopo, e isso entregava ao `CoTaskMemFree` o ponteiro para os parâmetros da ativação, que vivem na pilha. A correção é manter o `PROPVARIANT` em `ManuallyDrop`; o motivo está comentado no código.

## Perguntas 4 e 5

Ainda não testadas. A pergunta 3 (anti-cheat) segue sendo respondida a cada jogo da rodada 2: anote qualquer aviso, expulsão ou erro do anti-cheat enquanto o probe estiver aberto.
