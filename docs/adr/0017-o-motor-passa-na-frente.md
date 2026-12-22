# 0017. Passar na frente dos programas ocupados

- Situação: Aceita
- Data: 2026-12-21

## Contexto

Um jogo costuma abrir o áudio enquanto carrega, com todos os núcleos ocupados. O motor decide em menos de 1 ms ([0009](0009-decisao-na-thread-do-windows.md)), mas só depois de ganhar um núcleo, e o jogo mais rápido medido toca 8 ms depois de abrir o áudio ([pesquisa](../pesquisa/primeiro-som.md)).

O tempo foi medido no GitHub, em 4 núcleos com 8 programas em laço, da abertura do áudio até o volume baixar:

| Prioridade do motor | Aberturas | Passaram de 8 ms | A mais lenta |
| --- | --- | --- | --- |
| Normal | 70 | 2 | 39,3 ms |
| Acima do normal | 60 | 0 | 0,1 ms |
| Alta | 60 | 0 | 0,1 ms |

## Decisão

**O motor roda com prioridade alta.** Ele dorme quase o tempo todo e, quando acorda, tem que responder na hora, que é o caso para o qual a Microsoft a indica. A interface, que ele abre, continua na normal.

## Alternativas

- **Prioridade normal.** Os casos tardios são raros, mas são justamente o susto que o Stapes promete evitar.
- **Acima do normal.** Foi igual na medida, contra programas em segundo plano. O Windows ainda sobe por instantes as threads do jogo que está na frente, e elas empatariam com o motor. Isso não foi medido.
- **Só a thread do aviso.** Ela é do Windows, que a cria e a acorda. O motor só poderia mudá-la depois de ela já ter esperado.

## Consequências

- Um defeito que deixasse o motor em laço pesaria mais no computador. O teste de [desempenho](../desempenho.md) reprova um motor que gasta CPU à toa.
- Enquanto mede um jogo, o motor também passa na frente dele, por menos de 1% da CPU.
