# Estimativa

Feita com o método [agent-estimation](https://github.com/ZhangHanDong/agent-estimation): o trabalho é contado em **rodadas** de um agente de IA (pensar, escrever código, executar, verificar, corrigir), não em dias de um desenvolvedor. Cada módulo recebe rodadas-base pela tabela de padrões e um coeficiente de risco. O tempo de relógio só é calculado no fim.

Tabelas usadas pelo método:

- **Rodadas-base**: padrão conhecido 1–2 · complexidade moderada 3–5 · pouco documentado ou específico de plataforma 5–10 · alta incerteza 8–15.
- **Risco**: baixo 1,0 · médio 1,3 · alto 1,5 · muito alto 2,0.
- **Integração**: 10 a 20% das rodadas-base (usei 15%).
- **Minutos por rodada**: 4 para domínio complexo revisado com cuidado, 5 quando o usuário precisa testar à mão (aqui: abrir jogos de verdade).

### Tarefa: Stapes 1.0, do protótipo ao lançamento na Steam

#### Módulos

| # | Módulo | Base | Risco | Efetivas | Observações |
| --- | --- | --- | --- | --- | --- |
| 1 | Fundação do monorepo, ferramentas e CI | 2 | 1,0 | 2 | Feito nesta sessão, falta compilar |
| 2 | Núcleo: unidades, regras de ganho, máquina de estados | 3 | 1,0 | 3 | Escrito com testes, falta compilar |
| 3 | Steam: VDF, bibliotecas, manifestos, registro | 3 | 1,3 | 4 | Parsers escritos; falta a leitura do registro |
| 4 | Protótipo da fase 0: sessões WASAPI, volume, cronometragem | 8 | 2,0 | 16 | Comportamento de tempo pouco documentado; pode mudar o rumo do produto |
| 5 | Captura por processo + medição EBU R128 | 6 | 1,5 | 9 | API recente, com peculiaridades conhecidas |
| 6 | Troca de dispositivo e várias saídas de áudio | 4 | 1,5 | 6 | Bluetooth e USB se comportam diferente |
| 7 | Banco local: SQLite, migrações, diário de volumes | 3 | 1,0 | 3 | Padrão conhecido |
| 8 | Motor: composição, bandeja, atalhos, inicialização, instância única | 5 | 1,3 | 7 | |
| 9 | IPC: named pipe, reconexão, versão | 4 | 1,3 | 5 | Tipos já escritos |
| 10 | Base da interface: Tauri 2, Svelte 5, tokens, ciclo de vida da janela | 5 | 1,5 | 8 | Janela aquecida e encerrada sob demanda |
| 11 | Painel da bandeja com medidor ao vivo | 5 | 1,3 | 7 | O design já está pronto |
| 12 | Aviso de abertura + detecção de tela cheia | 3 | 1,3 | 4 | |
| 13 | Janela principal: biblioteca, detalhe, gráfico, ajustes | 6 | 1,3 | 8 | |
| 14 | Primeira execução com som de teste | 3 | 1,0 | 3 | |
| 15 | API da comunidade: Workers, D1, mediana, anti-abuso | 4 | 1,3 | 5 | |
| 16 | Cliente da comunidade: opt-in, cache, download ao instalar | 3 | 1,3 | 4 | |
| 17 | Instalador, assinatura de código, atualização automática | 4 | 1,5 | 6 | Depende de certificado |
| 18 | Steamworks e empacotamento para a loja | 4 | 1,5 | 6 | |
| 19 | Ajuste fino de desempenho e testes de orçamento | 4 | 1,3 | 5 | |

#### Resumo

- Rodadas-base: 79
- Integração: +12 rodadas (15% da base)
- Total ajustado ao risco: 123 rodadas
- Tempo sequencial: 492 a 615 minutos, ou seja, **cerca de 8 a 10 horas de sessão** (a 4–5 min por rodada)

Execução em ondas (vários agentes em paralelo):

- Onda 1: fundação → 2 rodadas
- Onda 2: núcleo, Steam, API da comunidade, base da interface → 8 rodadas
- Onda 3: protótipo da fase 0, banco local, IPC, painel da bandeja → 16 rodadas
- Onda 4: captura e medição, dispositivos, janela principal, aviso, primeira execução → 9 rodadas
- Onda 5: composição do motor, cliente da comunidade → 7 rodadas
- Onda 6: desempenho, instalador, Steamworks → 6 rodadas
- Coordenação: +3 rodadas
- Integração: +12 rodadas
- Tempo em paralelo: 63 rodadas, ou 252 a 315 minutos, **cerca de 4 a 5 horas de sessão**, com até 5 agentes
- Ganho sobre o sequencial: cerca de 49%

#### Maiores riscos

1. **Pergunta 1 da fase 0.** Se o primeiro som sair antes de o volume ser aplicado, o módulo 4 pode dobrar e a solução muda (pré-gravar o volume por app, ou um caminho mais pesado). É o único risco que muda a arquitetura.
2. **Anti-cheat.** Improvável, porque o Stapes só usa o mixer. Mas se um anti-cheat reclamar da captura por processo, a medição passa a depender só da comunidade e de uma leitura de pico mais simples.
3. **Áudio espacial (Atmos, Sonic).** Pode exigir um caminho de medição separado.
4. **Assinatura de código e aprovação da Valve.** Não consomem rodadas, mas consomem dias de calendário (ver abaixo).

### Fase 3 em detalhe (2026-12-01)

Feita depois das telas aprovadas, com o que as fases 1 e 2 ensinaram. A janela principal pede ao motor coisas que ele ainda não tem: a lista de jogos, o histórico de volume, os dois modos, atalhos globais e o som de teste.

| # | Módulo | Base | Risco | Efetivas |
| --- | --- | --- | --- | --- |
| 3.1 | Janela principal: base, navegação, tema | 3 | 1,3 | 4 |
| 3.2 | Biblioteca com capas da Steam | 4 | 1,3 | 5 |
| 3.3 | Detalhe do jogo e ações | 3 | 1,0 | 3 |
| 3.4 | Ajustes, modos e atalhos globais | 5 | 1,3 | 7 |
| 3.5 | Primeira execução | 3 | 1,0 | 3 |
| 3.6 | Som de teste | 3 | 1,5 | 5 |
| 3.7 | Histórico de volume e gráfico | 4 | 1,5 | 6 |
| 3.8 | Notar mudanças de volume dentro do jogo (era o modo "Nivelar todos") | 4 | 1,5 | 6 |
| 3.9 | Estados vazios, tema claro, acessibilidade, revisão visual | 3 | 1,0 | 3 |

- Rodadas-base: 32; ajustadas ao risco: 42; integração: +5.
- **Total: cerca de 47 rodadas.** A estimativa inicial (módulos 13 e 14, 11 rodadas) não previa os dois modos, o teto do mixer, o histórico de volume nem os atalhos globais.

### Refinamento antes do beta (2026-12-02)

As quatro etapas dos [próximos passos](roadmap.md#próximos-passos), já ajustadas ao risco:

| Etapa | Rodadas |
| --- | --- |
| 1. Jogos de verdade | 6 |
| 2. Refinamento visual | 10 |
| 3. O que falta da fase 3: 3.5 a 3.9, pausa e atalhos | 27 |
| 4. Robustez | 8 |

**Total: cerca de 51 rodadas**, ou 3 h 30 a 4 h 15 de sessão a 4–5 min por rodada. O refinamento visual é o número menos certo: depende da lista de quem usa.

## O que não está nas rodadas

O método mede o trabalho do agente com você revisando. Estes itens são tempo seu ou de terceiros, e somam no calendário:

| Item | Quem | Tempo |
| --- | --- | --- |
| Instalar Rust e as Build Tools de C++ | Uma vez, no seu PC | 20 a 40 min |
| Jogar com o protótipo ligado (fase 0) | Você e amigos | 1 a 2 h |
| Medir os 200 jogos mais jogados para a comunidade | Você e amigos, em parte automatizado | 4 a 7 h |
| Verificação de identidade para assinatura de código | Microsoft | 1 a 5 dias |
| Beta com amigos | Amigos | 2 semanas |
| Revisão da página e do build pela Valve | Valve | 3 a 7 dias |

## Calibração

O arquivo de exemplos de calibração do método não estava disponível no repositório dele no momento desta estimativa. Por isso, as rodadas reais de cada fase são registradas aqui e usadas para corrigir as próximas.

| Data | Módulo | Estimado | Real | Observação |
| --- | --- | --- | --- | --- |
| 2026-11-29 | 1. Fundação, ferramentas e CI | 2 | 6 | Formatação e lints só puderam ser verificados no CI antes de o Rust estar instalado |
| 2026-11-29 | 2. Núcleo | 3 | 2 | |
| 2026-11-29 | 3. Steam (parsers, sem registro) | 4 | 2 | |
| 2026-11-29 | 9. IPC (só os tipos) | 5 | 1 | Falta o transporte por pipe |
| 2026-11-29 | 4. Protótipo da fase 0 (pergunta 1, som sintético e R6) | 16 | 10 | O código COM compilou de primeira |
| 2026-11-29 | 5. Captura por processo + EBU R128 | 9 | 9 | Inclui achar e corrigir a corrupção de heap do `PROPVARIANT`; falta o teste com som |
| 2026-11-29 | 7. Banco local e diário | 3 | 3 | |
| 2026-11-29 | 8. Motor (sem bandeja e atalhos) | 7 | 6 | Teste de ponta a ponta mudo, com travamento simulado |
| 2026-11-30 | 9. IPC: pipes, reconexão, versão | 5 | ≈4 | Contagem aproximada. A corrida do estado na conexão só apareceu ao medir o painel |
| 2026-11-30 | 10 a 12. Base da interface, painel e aviso | 19 | ≈22 | Contagem aproximada. Inclui janelas sob demanda, o foco no clique da bandeja, a WebView2 sem GPU e achar o build que carregava o servidor de desenvolvimento |
| 2026-12-01 | 3.1 a 3.4. Janela principal, biblioteca, detalhe, ajustes e os dois modos | 19 | ≈18 | Contagem aproximada. Faltam os atalhos globais |
| 2026-12-02 | Revisão de arquitetura: volume devolvido ao fechar, motor que não espera a interface, módulos menores | não estimado | ≈12 | Contagem aproximada. Nove problemas achados na revisão, nenhum relatado por quem usa |
