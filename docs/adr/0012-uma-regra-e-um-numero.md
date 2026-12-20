# 0012. Uma regra e um número de 0 a 100

- Status: Aceito
- Data: 2026-12-03, revisto em 2026-12-04 (as exceções viraram uma só) e em 2026-12-20 (a exceção é desligar a proteção do jogo, e um programa pode sair da biblioteca)

## Contexto

O Stapes tinha dois modos. "Contra susto" deixava um jogo tocar até 4 dB acima da referência, e "Nivelar todos" levava todos até ela. As telas mostravam LUFS e dB, com números negativos e zero.

Quem usa não entendeu: o que é a referência, o que significa −21, por que o Unravel Two ficou em 0 dB e não em −11, e por que um jogo acima da referência não era baixado. A referência de −21 LUFS também nunca foi escolhida por ninguém: era o valor inicial do código.

## Decisão

**Uma regra.** O jogador tem um volume, "Seu volume". Um jogo mais alto é baixado até ele. Um mais baixo fica como está, porque o Stapes só abaixa ([ADR 0008](0008-sem-injecao.md)). Não há mais modos nem margem.

**Um número de 0 a 100, em que o dobro soa como o dobro do volume.** Ele substitui LUFS e dB em todas as telas:

```
número = 100 × 2^((LUFS + 10) / 10)
```

10 dB a mais soam, para a maioria das pessoas, como o dobro do volume, e −10 LUFS é tão alto quanto os jogos mais altos. O meio da escala, 50, é −20 LUFS e vale até o jogador escolher.

| Jogo | Medido | Número |
| --- | --- | --- |
| Unravel Two | −32,0 LUFS | 22 |
| For Honor | −27,0 LUFS | 31 |
| Resident Evil 5 | −20,1 LUFS | 50 |
| Rainbow Six Siege, como o jogador o deixou | −17,5 LUFS | 59 |
| Um jogo muito alto | −12,0 LUFS | 87 |

A conversão fica só na interface (`apps/ui/src/lib/levels.ts`). O motor, o banco e o contrato continuam em LUFS e dB, as unidades em que o cálculo é exato. "Detalhes técnicos", no detalhe do jogo, ainda as mostra.

**O jogador escolhe o volume dele ouvindo.** A seção "Seu volume" toca uma cena, que só começa quando ele clica e entra do silêncio. Também mostra os jogos medidos na mesma escala, e o que acontece com cada um enquanto ele move o controle. Até ele escolher, a biblioteca o convida.

**O Stapes protege todos os jogos, e o jogador pode tirar um.** Quem joga um competitivo pode querer ouvi-lo acima do próprio volume. "Desligar a proteção", no painel da bandeja e no detalhe, faz isso. A tecla diz embaixo do nome o que acontece, "O jogo toca no volume original", e tem o escudo do Stapes riscado:

- Pede confirmação, porque tira a proteção, e diz o que muda: para que número o jogo vai, quanto isso é mais alto que o volume do jogador, e que o Stapes não o segura se um dia ele abrir alto demais.
- Com o jogo aberto, o volume sobe em 3 s até o que o jogador deixou no mixer, sem degrau. O jogo continua no painel, como "Sem proteção", até fechar.
- Da próxima abertura em diante o Stapes não toca no jogo nem o acompanha, nem na primeira vez.
- "Ligar a proteção" também pede confirmação, porque muda o som na hora, e diz para que número o jogo desce. Um jogo ainda sem medição volta para trás do escudo e é medido.
- Num jogo que já é mais baixo que o volume do jogador, a pergunta diz que hoje nada muda.

"Volume deste jogo" continua existindo para o meio-termo: muda só aquele jogo, até o volume original dele, e mantém a proteção. As teclas − e + andam de 5 em 5, para chegar logo, e arrastar a capa ou usar as setas do teclado anda de 1 em 1, para o ajuste fino.

**O que não é jogo sai da biblioteca.** A Steam também vende programas, como o DSX, que controla o gatilho do controle. "Não é um jogo" fica na borda de baixo do detalhe, ao lado de "Detalhes técnicos": quase nunca se usa, e por isso não disputa com as teclas de proteção. Pergunta antes e diz onde achar de volta.

- O programa some da biblioteca, das contagens, do painel e de "Seu volume", e o Stapes não mexe mais no som dele. Se estiver aberto, o volume sobe até o original em 3 s, sem degrau, e só então o motor o solta.
- Ele fica guardado no filtro "Não são jogos", que só existe quando há algum. De lá, "É um jogo" o traz de volta com tudo o que o Stapes já sabia dele.
- É diferente de desligar a proteção: um jogo sem proteção continua sendo um jogo, e continua na lista.

**A proteção na primeira vez se explica com um exemplo.** É o volume de um jogo de 87 no tempo: o silêncio, o jogo abrindo baixo, e a virada até o volume do jogador depois de medido. A linha clara é o que ele ouve. A pontilhada é o salto que o jogo daria, "87 sem o Stapes", e o amarelo entre as duas é o que o Stapes tira. Embaixo, Leve, Médio e Forte (−6, −12 e −20 dB) são três teclas, cada uma com o próprio escudo: só o contorno, meio escudo e o escudo inteiro, com três, duas e uma barra de som dentro. Escolher uma só muda a altura em que o jogo abre, 57, 38 ou 22. Onde ele acaba não se mexe, porque é sempre o volume do jogador.

## O que o Stapes não sabe

O Stapes ouve só o som final do jogo. Um Rainbow Six que o jogador ajustou nas opções do jogo e um que já vem nesse volume soam iguais para ele. Por isso não dá para adivinhar que 59 é de propósito: o jogador precisa dizer, desligando a proteção dele.

Ele também mede só na primeira abertura, para não pesar durante a partida. Depois de mudar o volume dentro do jogo, é preciso pedir "Medir de novo". Também tem confirmação, porque o jogo volta a abrir baixo até ser medido.

## Alternativas consideradas

- **Manter a margem de 4 dB.** Deixava o Rainbow Six como estava, mas era uma segunda regra, e o número da referência não era o volume em que os jogos paravam.
- **Ignorar diferenças de até 1 dB.** Ninguém ouve essa diferença, e a regra deixaria de bater com os números na tela.
- **Porcentagem.** Parece o volume do Windows, que é outra coisa: 50% lá não é 50 aqui.
- **Guardar o volume de cada jogo como um número fixo.** Ao trocar de fone e mudar "Seu volume", os jogos ajustados ficariam para trás. O ajuste continua relativo, e o número mostrado acompanha.
- **Usar um jogo como "Seu volume".** Um botão por jogo, ao lado do controle que já faz isso. Quem usa não viu utilidade: um jogo competitivo alto é uma exceção, e não o volume que ele quer para todos.
- **Sugerir a exceção pelas horas de jogo da Steam.** Horas não dizem se o jogador quer aquele volume, e a sugestão seria mais uma coisa para entender.
- **Chamar a exceção de "Nunca baixar" e "Voltar a proteger".** Foram os primeiros nomes. Quem usa achou confuso: diziam o que o Stapes deixa de fazer, e não eram o contrário um do outro. "Desligar" e "ligar a proteção" são.
- **Esquecer na hora um jogo aberto sem proteção.** Ele sumiria do painel logo depois do clique, sem o botão para voltar atrás.
- **Um tom ou ruído como som de teste.** Ninguém joga ouvindo ruído rosa. A cena tem passos, música, chuva e uma explosão ao longe, toda gerada por `tools/scene/scene.py`, então não há nada para licenciar.

- **Um botão "Não é um jogo" junto das teclas de proteção.** Três teclas iguais dariam o mesmo peso a algo que se usa uma vez na vida.
- **Apagar o programa da biblioteca, sem filtro.** Um clique errado não teria volta, porque a Steam o lista de novo a cada leitura.
- **Descobrir sozinho o que não é jogo.** O manifesto que o Stapes lê de cada jogo não diz o tipo. Ele está no `appinfo.vdf`, um arquivo binário da Steam sem documentação, que já mudou de formato. Se muita gente precisar do botão, vale reconsiderar.
- **O volume de um jogo de 1 em 1 também nas teclas.** De 87 a 47 seriam 40 cliques.
- **Explicar a primeira vez com barras.** Foram três versões: marcas no medidor, que não pareciam clicáveis; barras chegando com uma placa atravessando, que distraíam; e uma onda de som cortada. Todas diziam quanto o Stapes tira, e nenhuma dizia quando, nem que depois o jogo vai para o volume do jogador.

## Consequências

- O contrato vai para a versão 5: saem os modos, entra `referenceChosen`, um jogo aberto pode estar `ignored`, e `protect` desfaz `ignore`.
- Na versão 6 entram `isGame`, `notAGame` e `isAGame`, e o banco ganha a tabela `not_games`. Motor e interface precisam ser atualizados juntos.
- A referência guardada é apagada na atualização, porque queria dizer outra coisa. Vale 50 até o jogador escolher.
- Um jogo um pouco acima do volume do jogador, que o "Contra susto" deixava passar, agora é baixado.
- Os limites de "Seu volume" são 20 e 90, e o ajuste de um jogo vai de −24 a +24 dB, para alcançar o volume original de qualquer um.
- Com só um jogo fora da regra aberto, o ícone da bandeja fica em espera: o Stapes não está protegendo nada.
