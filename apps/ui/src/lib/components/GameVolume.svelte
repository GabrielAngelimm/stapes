<!--
  O volume de um jogo e o controle dele, numa peça só: o medidor é o trilho, e a capa de fader fica
  onde o jogo toca. As teclas − e + andam de 5 em 5, para chegar logo, e arrastar ou usar as setas do
  teclado anda de 1 em 1, para acertar. Os dois param no volume que o jogo teria sozinho e nunca
  passam do original. Quem tenta ir além vê o motivo acender embaixo do medidor, e só então.
-->
<script lang="ts">
  import type { Snippet } from "svelte";

  import { pull, walk } from "../fader";
  import { LIMITS } from "../format";
  import {
    LEVEL_MAX,
    gameStops,
    isMeasured,
    knownSound,
    limitOf,
    loweredBy,
    nearestStop,
    stopAfter,
    toLevel,
    type Sound,
    type Step,
    type Way,
  } from "../levels";
  import { LimitNote } from "../limit-note.svelte";
  import { bump } from "../motion";
  import type { GameTuning } from "../tuning.svelte";
  import Icon from "./Icon.svelte";
  import LevelMeter from "./LevelMeter.svelte";
  import VolumeFigure from "./VolumeFigure.svelte";

  interface Props {
    tuning: GameTuning;
    /** O som de agora, para um jogo aberto. Sem ele, o medidor mostra o volume conhecido. */
    live?: Sound | null;
    /** O número fica no meio, entre as teclas, como no detalhe de um jogo. */
    centered?: boolean;
    /** O que se diz embaixo do volume, em duas linhas. O motivo de ele não ir além toma o lugar delas. */
    children?: Snippet;
  }
  let { tuning, live = null, centered = false, children }: Props = $props();

  const game = $derived(tuning.game);
  const label = $derived(`Volume de ${game.title}`);
  /** Sem proteção, o volume é o do próprio jogo, e não há o que ajustar. */
  const stops = $derived(game.ignored || !isMeasured(game) ? [] : gameStops(game.loudnessLufs, tuning.referenceLufs));
  /** Aonde o jogo vai, mesmo enquanto o som ainda desliza até lá. */
  const level = $derived(isMeasured(game) ? toLevel(game.loudnessLufs - loweredBy(game, tuning.referenceLufs)) : 0);
  const stopFor = (step: Step) => stopAfter(stops, game.adjustmentDb, step);

  const note = new LimitNote();
  $effect(() => () => note.clear());
  let cap = $state<HTMLElement>();

  /** O volume não vai além: a capa bate na ponta, e o aviso diz por quê. */
  function refuse(way: Way) {
    if (!isMeasured(game)) return;
    note.light(limitOf(stops, game.loudnessLufs, way));
    if (cap) bump(cap, way === "lower" ? "left" : "right");
  }

  /** Uma tecla, da tela ou do teclado: anda até a parada ou, na ponta, diz por que não dá. */
  function press(step: Step, held = false) {
    const stop = stopFor(step);
    if (stop) {
      note.clear();
      if (held) tuning.hold(stop.adjustmentDb);
      else tuning.choose(stop.adjustmentDb);
      return;
    }
    // Uma tecla segurada na ponta é uma tentativa só.
    if (!held || !note.shown) refuse(step.way);
    note.leaveSoon();
  }
  /** O que um leitor de tela diz ao apertar − ou +: o volume novo. A capa já diz o dela, e o aviso, o motivo. */
  let said = $state("");
  function tap(step: Step) {
    press(step);
    said = `${Math.round(level)}`;
  }
  function onsettle() {
    if (tuning.held) tuning.choose(game.adjustmentDb);
  }

  /** Quanto a capa é puxada além da ponta até contar como tentativa: encostar nela, não conta. */
  const SLACK = 2;
  /** O lado para onde ela está sendo puxada além da ponta. */
  let pulled: Way | null = null;
  function beyond(at: number): Way | null {
    const [lowest, highest] = [stops[0], stops.at(-1)];
    if (highest && at > highest.level + SLACK) return "higher";
    return lowest && at < lowest.level - SLACK ? "lower" : null;
  }
  function onmove(at: number) {
    const stop = nearestStop(stops, at * LEVEL_MAX);
    if (stop) tuning.hold(stop.adjustmentDb);
    const way = beyond(at * LEVEL_MAX);
    if (way === pulled) return;
    pulled = way;
    if (way) refuse(way);
    else note.clear();
  }
  function letGo() {
    if (pulled) note.leaveSoon();
    pulled = null;
  }
  function ondrop(at: number) {
    letGo();
    const stop = nearestStop(stops, at * LEVEL_MAX);
    if (stop) tuning.choose(stop.adjustmentDb);
  }
  function oncancel() {
    letGo();
    tuning.release();
  }
</script>

<!-- Apagada, a tecla ainda responde: é apertando que se descobre por que ela está assim. -->
{#snippet key(way: Way, name: string, icon: "minus" | "plus")}
  {@const step = { way, stride: "wide" } as const}
  <button
    class="st-btn st-btn--icon"
    type="button"
    aria-label={name}
    aria-disabled={!stopFor(step)}
    onclick={() => tap(step)}
  >
    <Icon name={icon} />
  </button>
{/snippet}

<div class="game-volume" class:centered>
  <div class="top">
    <VolumeFigure {game} />
    {#if stops.length > 0}
      <div class="keys" role="group" aria-label={label}>
        {@render key("lower", "Mais baixo", "minus")}
        {@render key("higher", "Mais alto", "plus")}
      </div>
    {/if}
  </div>
  <div class="scale" class:dragging={tuning.held}>
    <LevelMeter
      sound={live ?? knownSound(game)}
      live={live !== null}
      referenceLufs={tuning.referenceLufs}
      large
      labelled
    />
    {#if stops.length > 0}
      <div class="rail st-rail" role="presentation" use:pull={{ onmove, ondrop, oncancel }}>
        <button
          class="st-cap"
          type="button"
          role="slider"
          aria-label={label}
          aria-valuemin={stops[0]?.level}
          aria-valuemax={stops.at(-1)?.level}
          aria-valuenow={Math.round(level)}
          style:left="{(100 * level) / LEVEL_MAX}%"
          use:walk={{ onstep: press, onsettle }}
          bind:this={cap}
        ></button>
      </div>
    {/if}
  </div>
  <div class="words" class:over={!children}>
    <!-- Só o aviso é dito em voz alta: a explicação que volta depois dele não é novidade. -->
    <div aria-live="polite">
      {#if note.shown}
        {#key note.shown.attempt}
          <p class="limit caption st-lines">
            <span>{LIMITS[note.shown.why][0]}</span>
            {#if children}<span>{LIMITS[note.shown.why][1]}</span>{/if}
          </p>
        {/key}
      {/if}
    </div>
    {#if !note.shown}{@render children?.()}{/if}
  </div>
  <span class="st-spoken" aria-live="polite">{said}</span>
</div>

<style>
  .game-volume {
    position: relative;
    display: grid;
    gap: var(--space-4);
  }
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    min-height: 34px;
  }
  .top :global(.measuring) {
    flex: 1;
  }
  .keys {
    display: flex;
    gap: var(--space-1);
  }
  .centered :global(.st-figure) {
    margin-inline: auto;
  }
  .centered .keys {
    display: contents;
  }
  .centered .keys > :first-child {
    order: -1;
  }
  .scale {
    position: relative;
  }
  /* A área de arrastar cobre o medidor e a altura da capa, e não o nome embaixo dele. */
  .rail {
    position: absolute;
    inset: -6px 0 auto;
    height: 28px;
  }
  .rail .st-cap {
    transition: left 0.24s var(--ease-settle);
  }
  .dragging .st-cap {
    transition-duration: 0.06s;
  }

  .words {
    text-align: center;
  }
  /* Sem nada escrito embaixo, o aviso cobre o nome do entalhe. */
  .words.over {
    --spread: -3px 0;
    position: absolute;
    inset: auto 0 -3px;
  }
  /* O aviso acende como uma luz da mesa. A faixa fica atrás das letras e fora da conta do tamanho: nada em
     volta se mexe. */
  .limit {
    position: relative;
    isolation: isolate;
    animation: arrive 0.26s var(--ease-settle);
  }
  .limit::before {
    content: "";
    position: absolute;
    inset: var(--spread, -8px 0);
    z-index: -1;
    border-radius: var(--radius-sm);
    background: var(--muff-wash);
    box-shadow: inset 0 0 0 1px color-mix(in oklab, var(--muff-ink), transparent 45%);
    animation: light-up 0.9s ease-out;
  }
  .limit > :first-child {
    font-weight: 600;
  }
  @keyframes arrive {
    from {
      opacity: 0;
      transform: scale(0.96);
    }
  }
  @keyframes light-up {
    from {
      background: color-mix(in oklab, var(--muff), var(--muff-wash) 35%);
    }
  }
</style>
