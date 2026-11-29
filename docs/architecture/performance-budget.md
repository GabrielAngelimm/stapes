# Orçamento de desempenho

O Stapes só é usado se ninguém perceber que ele está ligado. Estes números são requisito, não meta: um PR que estoura um orçamento não entra.

## Motor (`stapes-engine.exe`)

| Situação | CPU | Memória (working set) | Como é medido |
| --- | --- | --- | --- |
| Parado, nenhum jogo aberto | < 0,1% | < 15 MB | Monitor de recursos, 10 min |
| Protegendo 1 jogo (perfil conhecido) | < 0,2% | < 15 MB | Idem, com um jogo aberto |
| Medindo 1 jogo | < 1% | < 20 MB | Idem, durante os 20 s de medição |
| Painel aberto, medidor a 15 quadros/s | < 1% | < 20 MB | Idem, com o painel aberto |
| Tempo entre a sessão nascer e o volume ser aplicado | < 5 ms | n/a | Log com timestamps de alta resolução (fase 0) |
| Inicialização com o Windows | < 300 ms até o ícone aparecer | n/a | Log de inicialização |

## Interface (`stapes-ui.exe`)

| Situação | Meta |
| --- | --- |
| Primeira abertura do painel | < 450 ms até o primeiro quadro |
| Abertura com a interface aquecida | < 100 ms |
| Animações | 60 quadros/s, sem quadro perdido no medidor e nas molas |
| Memória enquanto aberta | < 120 MB (WebView2 incluído) |
| Memória depois de 10 min sem uso | 0: o processo é encerrado |

## Disco e rede

- Instalador menor que 10 MB.
- Banco local menor que 5 MB com 1.000 jogos.
- Nenhuma chamada de rede durante uma partida. Perfis da comunidade são baixados quando um jogo é instalado ou atualizado.

## Regras que mantêm os números

- O motor não tem loop de varredura: ele dorme até uma notificação do Windows chegar.
- A captura de áudio existe só enquanto um jogo é medido, e só para aquele processo.
- O medidor só envia quadros enquanto o painel está visível (`WatchMeters`).
- Nada de runtime assíncrono no motor: threads dedicadas e canais.
- Toda dependência nova entra com justificativa no PR. Tamanho do binário é verificado no CI a partir da fase 1.
