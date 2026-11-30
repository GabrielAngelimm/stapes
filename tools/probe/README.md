# stapes-probe

Protótipo da fase 0. Responde à pergunta que define o produto: **dá para baixar o volume de um jogo antes do primeiro som?**

Enquanto roda, toda sessão de áudio nova recebe um ganho de teste (−20 dB por padrão) no instante em que o Windows avisa que ela abriu. Em seguida, o probe vigia o medidor de pico da sessão até o primeiro som e registra o que veio primeiro.

Ao apertar Enter, ele restaura todos os volumes que mudou e grava um CSV.

```powershell
cargo run --release -p stapes-probe -- [--gain -20] [--report fase-0.csv]
```

O probe não toca em apps de chat, música ou navegador (Discord, Spotify, Chrome, Edge, Firefox e outros), nem nos sons do sistema.

O passo a passo do teste com jogos e os resultados ficam em [`docs/research/fase-0.md`](../../docs/research/fase-0.md).
