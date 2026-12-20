<!--
  O detalhe de um jogo: a arte inteira, o título na luz que sai dela, o volume dele, que se ajusta ali mesmo, e
  o que dá para fazer. Na borda de baixo fica o que quase nunca se usa: LUFS e dB, em "Detalhes
  técnicos", que sobe dali, e "Não é um jogo".
-->
<script lang="ts" module>
  /** Como o jogo chegou: com a gaveta, no lugar de outro com ela já aberta, ou na hora. */
  export type Arrival = "drawer" | "swap" | "still";
</script>

<script lang="ts">
  import Cover from "../../lib/components/Cover.svelte";
  import ActionSign, { type Action } from "../../lib/components/ActionSign.svelte";
  import GameActions from "../../lib/components/GameActions.svelte";
  import GameVolume from "../../lib/components/GameVolume.svelte";
  import Icon from "../../lib/components/Icon.svelte";
  import {
    LIMITS,
    NOT_A_GAME,
    describeLouder,
    describeSource,
    describeWhen,
    formatAutomatic,
    formatTechnical,
  } from "../../lib/format";
  import { gameImage, reveal } from "../../lib/image.svelte";
  import { gameVolume, isAdjusted, toLevel, type Limit } from "../../lib/levels";
  import { fade } from "../../lib/motion";
  import type { LibraryGame, SessionView, ToEngine } from "../../lib/protocol";

  interface Props {
    game: LibraryGame;
    session: SessionView | undefined;
    referenceLufs: number;
    arrival: Arrival;
    send: (message: ToEngine) => void;
    /** O jogador disse se isto é um jogo. */
    onisgame: (isGame: boolean) => void;
    onclose: () => void;
  }
  let { game, session, referenceLufs, arrival, send, onisgame, onclose }: Props = $props();

  let asking = $state<Action | null>(null);

  const banner = gameImage(() => game.art.banner);

  const loudness = $derived(session?.loudnessLufs ?? game.loudnessLufs);
  const gain = $derived(session?.gainDb ?? game.gainDb ?? 0);
  const adjustment = $derived(session?.adjustmentDb ?? game.adjustmentDb);
  const measuring = $derived(session?.state.kind === "measuring" ? session.state : null);
  const volume = $derived(gameVolume({ loudnessLufs: loudness, gainDb: gain }));
  const adjusted = $derived(!game.ignored && isAdjusted({ loudnessLufs: loudness, adjustmentDb: adjustment }, referenceLufs));
  const isYourVolume = $derived(loudness !== null && Math.round(toLevel(loudness)) === Math.round(toLevel(referenceLufs)));

  const when = $derived(
    session
      ? "Tocando agora"
      : game.lastSeenMs === null
        ? "Nunca aberto com o Stapes"
        : `Aberto ${describeWhen(game.lastSeenMs, Date.now())}`,
  );

  /** O jogador pediu "Medir de novo" com o jogo aberto: o volume de agora vale até ele fechar. */
  const waitsForMeasure = $derived(loudness !== null && game.loudnessLufs === null);

  /** O motivo de o volume não ir além, no lugar da explicação enquanto quem usa tenta. */
  let limit = $state<Limit | null>(null);
  /** Sempre duas frases, uma por linha: mudar o volume do jogo não empurra o que vem embaixo. */
  const explanation = $derived.by((): [string, string | null] => {
    if (limit) return LIMITS[limit];
    if (game.ignored) return ["A proteção está desligada.", "O jogo toca no volume original."];
    if (waitsForMeasure) return ["Este volume vale até o jogo fechar.", "Na próxima vez, o Stapes mede de novo."];
    if (measuring) return ["O jogo fica mais baixo até ser medido.", "Carregamento e silêncio não contam."];
    if (loudness === null) return ["O jogo abre mais baixo até ser medido.", "Depois, nunca passa do seu volume."];
    // A segunda linha é o caminho de volta.
    if (adjusted) return ["Você ajustou o volume deste jogo.", null];
    if (volume?.lowered) return ["Baixado até o seu volume.", `Sem isso, seria ${describeLouder(-gain)}.`];
    if (isYourVolume) return ["Já está no seu volume.", "O Stapes não precisa mexer nele."];
    return ["Já é mais baixo que o seu volume.", "O Stapes nunca aumenta o som de um jogo."];
  });

  /** Por que não dá para medir de novo agora: só uma medição feita neste PC pode ser refeita. */
  const remeasureBlocked = $derived.by(() => {
    if (game.ignored) return "Só com a proteção ligada";
    if (waitsForMeasure) return "Fica para a próxima vez que abrir";
    if (loudness === null) return "Ainda não foi medido";
    if (game.source.kind === "community") return "Ainda não foi medido neste PC";
    return null;
  });

  /** Na troca, a gaveta inteira já se dissolve. Pelo teclado, só a arte: a nova ainda vai abrir. */
  const leaving = $derived({ duration: arrival === "swap" ? 0 : 300 });
</script>

{#snippet details()}
  <ActionSign action="details" /><span class="st-pad__name">Detalhes</span><Icon name="chevron" />
{/snippet}

<aside class="detail {arrival}" aria-label={game.title}>
  {#if banner.url}
    <!-- A arte de outro jogo surge por cima da antiga, sem um instante vazio. -->
    <div class="hero">
      {#key banner.url}
        <div class="light" aria-hidden="true" out:fade={leaving}>
          <img class="st-reveal" src={banner.url} alt="" decoding="async" use:reveal />
        </div>
      {/key}
      <div class="art">
        {#key banner.url}
          <img class="st-reveal" src={banner.url} alt="" decoding="async" use:reveal onerror={banner.fail} out:fade={leaving} />
        {/key}
      </div>
    </div>
  {/if}

  {#key game.game}
    <div class="scroll st-scroll">
      <header class="who step">
        {#if !banner.url}
          <Cover game={game.game} title={game.title} art={game.art} large />
        {/if}
        <div class="names">
          <h2 class="t">{game.title}</h2>
          <div class="caption when">{when}</div>
        </div>
      </header>

      <!-- Medido ou não, cada coisa fica no mesmo lugar: medir de novo não puxa a tela para cima. -->
      <section class="card step" aria-label="Volume deste jogo">
        {#if game.isGame}
          <GameVolume
            title={game.title}
            loudnessLufs={loudness}
            gainDb={gain}
            adjustmentDb={adjustment}
            {referenceLufs}
            ignored={game.ignored}
            {measuring}
            centered
            bind:limit
            onchange={(db) => send({ type: "setAdjustment", game: game.game, db })}
          />
          <p class="caption muted st-lines" class:limit aria-live="polite">
            <span>{explanation[0]}</span>
            <span>
              {#if explanation[1] !== null}
                {explanation[1]}
              {:else if loudness !== null}
                <button class="st-link" type="button" onclick={() => send({ type: "setAdjustment", game: game.game, db: 0 })}>Voltar para {formatAutomatic(loudness, referenceLufs)}</button>
              {/if}
            </span>
          </p>
        {:else}
          <div class="st-head">
            <p class="heading">{NOT_A_GAME}</p>
            <p class="caption muted st-lines">
              <span>Ele fica fora da sua biblioteca.</span><span>O Stapes não mexe no som dele.</span>
            </p>
          </div>
        {/if}
      </section>

      <div class="step">
        <GameActions
          loudnessLufs={loudness}
          adjustmentDb={adjustment}
          {referenceLufs}
          isGame={game.isGame}
          ignored={game.ignored}
          playing={session !== undefined}
          onignore={(ignored) => send({ type: ignored ? "ignore" : "protect", game: game.game })}
          remeasure={{ blocked: remeasureBlocked, run: () => send({ type: "remeasure", game: game.game }) }}
          {onisgame}
          bind:asking
        />
      </div>
    </div>

    {#if game.isGame}
      <footer class="foot step">
        <button class="st-pad st-pad--half" type="button" onclick={() => (asking = "notAGame")}>
          <ActionSign action="notAGame" /><span class="st-pad__name">{NOT_A_GAME}</span>
        </button>
        {#if loudness !== null}
          <details>
            <summary class="st-pad st-pad--half">{@render details()}</summary>
            <dl class="caption">
              <div><dt>Volume do jogo</dt><dd class="readout-sm">{formatTechnical(loudness, "LUFS")}</dd></div>
              <div><dt>Mudança do Stapes</dt><dd class="readout-sm">{formatTechnical(gain, "dB")}</dd></div>
              <div><dt>Origem</dt><dd>{describeSource(session?.source ?? game.source)}</dd></div>
            </dl>
          </details>
        {:else}
          <button class="st-pad st-pad--half" type="button" disabled>{@render details()}</button>
        {/if}
      </footer>
    {/if}
  {/key}

  <button class="close" class:over-art={banner.url} type="button" aria-label="Fechar o detalhe" onclick={onclose}>
    <Icon name="close" />
  </button>
</aside>

<style>
  /* A arte em cima e a borda de baixo ficam paradas: só rola o que está entre elas. */
  .detail {
    --inset: 20px;
    /* A folga em volta do título e entre as partes. */
    --gap: var(--space-4);
    /* Quanto o conteúdo espera antes de assentar: a gaveta ou a capa chega primeiro. */
    --wait: 0s;
    position: relative;
    z-index: 0;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--surface);
    border-left: 1px solid var(--line);
    overflow: hidden;
  }
  .detail.drawer {
    --wait: 0.12s;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    padding: var(--gap) calc(var(--inset) - var(--scrollbar)) var(--space-3) var(--inset);
  }
  .scroll > * {
    flex: none;
  }
  /* A arte inteira, sem nada por cima, na proporção da arte da Steam. Ela acaba numa divisão limpa, e a
     luz dela começa ali: é a mesma imagem refletida e desfocada, que some no fundo atrás do título. */
  .hero {
    flex: none;
    position: relative;
    aspect-ratio: 460 / 215;
  }
  .art {
    display: grid;
    height: 100%;
  }
  .art img {
    grid-area: 1 / 1;
    display: block;
    width: 100%;
    height: 100%;
    min-height: 0;
    object-fit: cover;
  }
  .light {
    position: absolute;
    z-index: -1;
    inset: 100% 0 auto;
    height: 150px;
    overflow: clip;
    /* O título fica em cima dela, e tem que ser lido com qualquer jogo. */
    mask-image: linear-gradient(
      to bottom,
      rgb(0 0 0 / 50%),
      rgb(0 0 0 / 39%) 20%,
      rgb(0 0 0 / 29%) 40%,
      rgb(0 0 0 / 17%) 62%,
      rgb(0 0 0 / 6%) 84%,
      transparent
    );
    pointer-events: none;
  }
  /* Passa das bordas para o desfoque não as clarear. */
  .light img {
    position: absolute;
    inset: -40px;
    width: calc(100% + 80px);
    height: calc(100% + 80px);
    object-fit: cover;
    transform: scaleY(-1);
    filter: blur(22px) saturate(1.35);
  }
  /* Com a gaveta, cada parte assenta logo depois da de cima. */
  .drawer .step {
    animation: settle 0.4s cubic-bezier(0.2, 0.8, 0.2, 1) var(--wait) backwards;
  }
  .drawer .step:nth-child(2) {
    animation-delay: calc(var(--wait) + 0.05s);
  }
  .drawer .step:nth-child(3) {
    animation-delay: calc(var(--wait) + 0.1s);
  }
  /* Encostado na borda de baixo, este só aparece. */
  .drawer .foot.step {
    animation-name: appear;
    animation-delay: calc(var(--wait) + 0.1s);
  }
  @keyframes settle {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
  @keyframes appear {
    from {
      opacity: 0;
    }
  }
  /* O logo da arte, o título, o volume e a explicação ficam no mesmo eixo. As ações são uma lista, e
     começam à esquerda. */
  .who,
  .card > .caption,
  .card > .st-head {
    text-align: center;
  }
  /* Cabe um título de duas linhas, e o de uma fica no meio: a mesma folga até a arte e até o cartão,
     contada das letras (`text-box`), e não da linha. De um jogo para outro, o cartão e as teclas não saem
     do lugar. */
  .who {
    display: grid;
    gap: 14px;
    place-items: center;
    place-content: center;
    min-height: 68px;
  }
  /* Numa janela baixa, a arte cede um pouco da altura para o resto caber. */
  @media (height < 640px) {
    .detail {
      --gap: var(--space-3);
    }
    .hero {
      aspect-ratio: auto;
      height: 17vh;
    }
    .who {
      min-height: 46px;
    }
  }
  .names {
    display: grid;
    gap: var(--space-1);
    justify-items: center;
    min-width: 0;
  }
  .t {
    font: 660 22px/26px var(--font-display);
    font-stretch: 116%;
    letter-spacing: -0.015em;
    overflow-wrap: anywhere;
    text-wrap: balance;
    text-box: trim-start cap alphabetic;
  }
  .when {
    text-box: trim-end cap alphabetic;
    color: color-mix(in oklab, var(--ink), var(--ink-muted) 35%);
  }
  .card {
    --behind: var(--surface-raised);
    display: grid;
    gap: 14px;
    padding: var(--space-4);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
  }

  .close {
    position: absolute;
    top: var(--space-2);
    right: var(--space-2);
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    padding: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--ink-muted);
    transition:
      background-color 0.14s,
      color 0.14s;
  }
  .close:hover {
    background: var(--control);
    color: var(--ink);
  }
  /* Sobre a arte, que pode ser de qualquer cor, o botão leva o próprio fundo. */
  .close.over-art {
    background: rgb(15 17 19 / 72%);
    color: #f3efe6;
  }
  .close.over-art:hover {
    background: rgb(15 17 19 / 92%);
  }

  .limit {
    color: var(--ink);
  }
  .card > .caption {
    transition: color 0.16s;
  }

  /* Duas teclas iguais. Os detalhes abrem embaixo das duas, e a seta aponta para cima, que é para onde a
     borda vai. Antes de medir, não há detalhe para mostrar, e a tecla espera apagada no mesmo lugar. */
  .foot {
    flex: none;
    display: grid;
    grid-template-columns: 1fr 1fr;
    column-gap: var(--space-2);
    padding: var(--space-2) var(--inset);
    border-top: 1px solid var(--line);
  }
  details {
    display: contents;
  }
  details::details-content {
    grid-column: 1 / -1;
  }
  summary {
    list-style: none;
    cursor: default;
  }
  .foot :global(.st-ico) {
    transform: rotate(-90deg);
    transition: transform 0.28s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  summary:hover :global(.st-ico) {
    transform: translateY(-2px) rotate(-90deg);
  }
  details[open] summary :global(.st-ico) {
    transform: rotate(90deg);
  }
  details[open] summary:hover :global(.st-ico) {
    transform: translateY(2px) rotate(90deg);
  }
  /* Aberta, a tecla fica acesa. */
  details[open] :global(.bars) {
    stroke: var(--muff-ink);
  }
  details[open] dl > div {
    animation: settle 0.3s cubic-bezier(0.2, 0.8, 0.2, 1) backwards;
  }
  details[open] dl > div:nth-child(2) {
    animation-delay: 0.03s;
  }
  details[open] dl > div:nth-child(3) {
    animation-delay: 0.06s;
  }
  dl {
    display: grid;
    gap: 2px;
    padding: var(--space-2) 0 0;
  }
  dl > div {
    display: flex;
    justify-content: space-between;
    gap: var(--space-3);
  }
  dt {
    color: var(--ink-muted);
  }
</style>
