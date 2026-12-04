<!--
  O detalhe de um jogo: em que volume ele toca e por quê, o volume só dele e o que dá para fazer.
  LUFS e dB ficam em "Detalhes técnicos".
-->
<script lang="ts">
  import Cover from "../../lib/components/Cover.svelte";
  import GameVolumeStep from "../../lib/components/GameVolumeStep.svelte";
  import Icon from "../../lib/components/Icon.svelte";
  import LevelMeter from "../../lib/components/LevelMeter.svelte";
  import MeasureProgress from "../../lib/components/MeasureProgress.svelte";
  import VolumeReadout from "../../lib/components/VolumeReadout.svelte";
  import {
    describeSource,
    describeVolume,
    describeWhen,
    describeWithoutStapes,
    formatLevel,
    formatTechnical,
  } from "../../lib/format";
  import { gameImage } from "../../lib/image.svelte";
  import { canBeYourVolume, gainFor, gameVolume, isAdjusted, toLevel } from "../../lib/levels";
  import type { LibraryGame, SessionView, ToEngine } from "../../lib/protocol";

  interface Props {
    game: LibraryGame;
    session: SessionView | undefined;
    referenceLufs: number;
    send: (message: ToEngine) => void;
    onclose: () => void;
  }
  let { game, session, referenceLufs, send, onclose }: Props = $props();

  const banner = gameImage(() => game.art.banner);

  const loudness = $derived(session?.loudnessLufs ?? game.loudnessLufs);
  const gain = $derived(session?.gainDb ?? game.gainDb ?? 0);
  const adjustment = $derived(session?.adjustmentDb ?? game.adjustmentDb);
  const measuring = $derived(session?.state.kind === "measuring" ? session.state : null);
  const volume = $derived(gameVolume({ loudnessLufs: loudness, gainDb: gain }));
  const adjusted = $derived(!game.ignored && isAdjusted(adjustment));
  /** O volume em que o jogo tocaria sem o ajuste do jogador. */
  const automatic = $derived(loudness === null ? null : formatLevel(loudness + gainFor(loudness, 0, referenceLufs)));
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

  const explanation = $derived.by(() => {
    if (game.ignored) return "O Stapes não mexe no volume deste jogo.";
    if (waitsForMeasure) return "O Stapes mede este jogo de novo na próxima vez que ele abrir.";
    if (measuring)
      return "O jogo começa mais baixo enquanto o Stapes ouve o som dele. Telas de carregamento e silêncio não contam.";
    if (loudness === null)
      return "Na próxima vez que abrir, o jogo começa mais baixo enquanto o Stapes mede o volume dele. Depois vai para o seu volume, ou fica como é, se for mais baixo.";
    const reason = describeVolume({ loudnessLufs: loudness, gainDb: gain, adjustmentDb: adjustment }, referenceLufs);
    if (adjusted) return `${reason}. Sem ele, o jogo tocaria em ${automatic}.`;
    if (volume?.lowered) return `${reason}. Sem o Stapes, este jogo soaria ${describeWithoutStapes(gain)}.`;
    if (isYourVolume) return `${reason}. O Stapes não precisa mexer nele.`;
    return `${reason} que o seu volume. O Stapes nunca aumenta um jogo, então ele fica como está.`;
  });

  interface Action {
    name: string;
    /** O que acontece, antes de o jogador clicar. */
    effect: string;
    run: () => void;
  }

  const actions = $derived.by((): Action[] => {
    const key = game.game;
    if (game.ignored) {
      const run = () => send({ type: "unignore", game: key });
      return [{ name: "Voltar a cuidar deste jogo", effect: "Vale a partir da próxima vez que ele abrir.", run }];
    }
    const list: Action[] = [];
    if (adjusted) {
      const run = () => send({ type: "setAdjustment", game: key, db: 0 });
      list.push({ name: "Tirar o seu ajuste", effect: `O jogo volta para ${automatic}.`, run });
    } else if (loudness !== null && !isYourVolume && canBeYourVolume(loudness)) {
      const effect = `Ele fica em ${formatLevel(loudness)}, e só os mais altos que isso são baixados.`;
      list.push({ name: "Usar como meu volume", effect, run: () => send({ type: "setReference", lufs: loudness }) });
    }
    const leave = loudness === null ? "O Stapes não mexe neste jogo, nem na primeira vez." : "O Stapes não mexe mais neste jogo.";
    list.push({ name: "Deixar como está", effect: leave, run: () => send({ type: "ignore", game: key }) });
    if (game.loudnessLufs !== null && game.source.kind !== "community") {
      const effect = "Para quando você muda o volume dentro do jogo.";
      list.push({ name: "Medir de novo", effect, run: () => send({ type: "remeasure", game: key }) });
    }
    return list;
  });
</script>

<aside class="detail st-scroll st-slide" aria-label={game.title}>
  <button class="close" class:over-art={banner.url} type="button" aria-label="Fechar o detalhe" onclick={onclose}>
    <Icon name="close" />
  </button>
  {#if banner.url}
    <img class="banner" src={banner.url} alt="" decoding="async" onerror={banner.fail} />
  {/if}

  <div class="content">
    <div class="d-top">
      {#if !banner.url}
        <Cover game={game.game} title={game.title} art={game.art} large />
      {/if}
      <div class="who">
        <h2 class="t">{game.title}</h2>
        <div class="caption muted">{when}</div>
      </div>
    </div>

    <div class="d-volume">
      {#if volume}<VolumeReadout {volume} large />{/if}
      {#if measuring}
        <MeasureProgress {...measuring} />
      {:else if loudness !== null && !game.ignored}
        <LevelMeter inputLufs={loudness} outputLufs={loudness + gain} {referenceLufs} labelled />
      {/if}
      <p class="explain caption">{explanation}</p>
    </div>

    {#if loudness !== null && !game.ignored && !measuring}
      <div class="own">
        <span class="caption">Volume deste jogo</span>
        <GameVolumeStep
          title={game.title}
          loudnessLufs={loudness}
          adjustmentDb={adjustment}
          {referenceLufs}
          onchange={(db) => send({ type: "setAdjustment", game: game.game, db })}
        />
      </div>
    {/if}

    <div class="acts">
      {#each actions as action (action.name)}
        <button class="act" type="button" onclick={action.run}>
          <span>{action.name}</span>
          <span class="caption muted">{action.effect}</span>
        </button>
      {/each}
    </div>

    {#if loudness !== null}
      <details class="tech caption">
        <summary><Icon name="chevron" />Detalhes técnicos</summary>
        <dl>
          <div><dt>Volume do jogo</dt><dd class="readout-sm">{formatTechnical(loudness, "LUFS")}</dd></div>
          <div><dt>Mudança do Stapes</dt><dd class="readout-sm">{formatTechnical(gain, "dB")}</dd></div>
          <div><dt>Origem</dt><dd>{describeSource(session?.source ?? game.source)}</dd></div>
        </dl>
      </details>
    {/if}
  </div>
</aside>

<style>
  .detail {
    position: relative;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border-left: 1px solid var(--line);
    min-height: 0;
    /* A arte vai até a borda: só há vão para a rolagem quando ela é precisa. */
    scrollbar-gutter: auto;
  }
  /* A proporção da arte da Steam. Numa janela baixa, ela encolhe antes de o detalhe rolar. */
  .banner {
    display: block;
    width: 100%;
    aspect-ratio: 460 / 215;
    min-height: 96px;
    object-fit: cover;
    flex: 0 1 auto;
  }
  .content {
    flex: 1 0 auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding: var(--space-4) 20px 20px;
  }
  .d-top {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .who {
    display: grid;
    gap: var(--space-1);
    min-width: 0;
  }
  .t {
    margin: 0;
    font: 620 18px/22px var(--font-display);
    font-stretch: 112%;
    letter-spacing: -0.01em;
    overflow-wrap: anywhere;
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
  .d-volume {
    display: grid;
    justify-items: start;
    gap: 14px;
  }
  .d-volume > :global(div) {
    width: 100%;
  }
  .explain {
    margin: 0;
    color: var(--ink-muted);
    text-wrap: pretty;
  }
  .own {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  /* As linhas vão até a borda do detalhe, para o destaque não apertar o texto. */
  .acts {
    display: grid;
    margin: 0 -20px;
    border-block: 1px solid var(--line);
  }
  .act {
    display: grid;
    gap: 2px;
    padding: 10px 20px;
    border: 0;
    background: transparent;
    color: var(--ink);
    font: 550 13px/18px var(--font-sans);
    text-align: left;
    cursor: pointer;
  }
  .act + .act {
    border-top: 1px solid var(--line);
  }
  .act:hover {
    background: var(--surface-raised);
  }
  .act:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  .act .caption {
    font-weight: 400;
  }

  .tech summary {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: -3px;
    color: var(--ink-muted);
    list-style: none;
    cursor: pointer;
  }
  .tech summary:hover {
    color: var(--ink);
  }
  .tech summary :global(svg) {
    width: 14px;
    height: 14px;
    transition: transform 0.12s;
  }
  .tech[open] summary :global(svg) {
    transform: rotate(90deg);
  }
  dl {
    display: grid;
    gap: 6px;
    margin: var(--space-2) 0 0;
  }
  dl > div {
    display: flex;
    justify-content: space-between;
    gap: var(--space-3);
  }
  dt {
    color: var(--ink-muted);
  }
  dd {
    margin: 0;
  }
</style>
