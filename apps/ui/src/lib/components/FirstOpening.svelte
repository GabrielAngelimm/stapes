<!--
  "Proteção na primeira vez": o som de um jogo alto abrindo. As barras inteiras são o jogo como ele
  é, e o miolo osso é o que o jogador ouve; o amarelo que sobra é o que o Stapes tira. Escolher uma
  opção só aperta ou solta o miolo, de uma vez: o resto do desenho não se mexe.
-->
<script lang="ts">
  import { cubicOut } from "svelte/easing";
  import { Tween, prefersReducedMotion } from "svelte/motion";

  import { FIRST_OPENING, firstOpening, firstOpeningExample } from "../levels";
  import { Optimistic } from "../optimistic.svelte";
  import { BAR, HALF, PITCH, drawBars, silentBars, waveOf } from "../wave";

  interface Props {
    blindShieldDb: number;
    onchange: (db: number) => void;
  }
  let { blindShieldDb, onchange }: Props = $props();

  /** Sobra em cima e embaixo para os nomes ao lado das barras mais altas. */
  const MARGIN = 10;
  const HEIGHT = 2 * (HALF + MARGIN);
  const CHANGE_MS = 320;

  const shield = new Optimistic(() => blindShieldDb);
  const chosen = $derived(firstOpening(shield.current));
  const example = $derived(firstOpeningExample(chosen.db));
  /** Quanto do som fica. */
  const kept = $derived(example.playing / example.original);

  function choose(db: number) {
    shield.choose(db);
    onchange(db);
  }

  /** Uma janela mais larga mostra mais som, e não barras mais gordas. */
  let width = $state(0);
  const wave = $derived(waveOf(Math.floor(width / PITCH)));
  const silent = $derived(silentBars(wave));
  const silence = $derived(drawBars(wave, 0, silent));
  const sound = $derived(drawBars(wave, silent));
  /** Onde começam as linhas até os nomes: logo depois da barra mais alta. */
  const peak = $derived((wave.indexOf(1) + 1) * PITCH + 2);

  // svelte-ignore state_referenced_locally
  const counted = new Tween(example.playing, { easing: cubicOut });
  $effect(() => {
    void counted.set(example.playing, { duration: prefersReducedMotion.current ? 0 : CHANGE_MS });
  });
</script>

<div class="first">
  <div class="intro">
    <h2 class="heading" id="g-first">Proteção na primeira vez</h2>
    <p class="caption muted">Um jogo novo abre mais baixo até o Stapes medir o volume dele.</p>
  </div>

  <div class="chart" style:--kept={kept} style:--half="{HALF}px" style:--change="{CHANGE_MS}ms">
    <div class="wave" bind:clientWidth={width} style:height="{HEIGHT}px">
      <svg {width} height={HEIGHT} viewBox="0 {-HEIGHT / 2} {width} {HEIGHT}" stroke-width={BAR} aria-hidden="true">
        <path class="level cut" d="M{peak} {-HALF}H{width}" />
        <path class="level heard" d="M{peak} 0H{width}" />
        <path class="silence" d={silence} />
        <path class="cut" d={sound} />
        <path class="core" d={sound} />
      </svg>
    </div>
    <p class="names">
      <span class="name-of cut"><b>{example.original}</b> sem o Stapes</span>
      <span class="name-of heard"><b>{Math.round(counted.current)}</b> com o Stapes</span>
    </p>
  </div>

  <div class="options" role="radiogroup" aria-labelledby="g-first" style:--at={FIRST_OPENING.findIndex(({ db }) => db === chosen.db)}>
    <span class="ring" aria-hidden="true"></span>
    {#each FIRST_OPENING as option (option.db)}
      <label class="option st-key">
        <input
          class="st-radio"
          type="radio"
          name="first-opening"
          checked={option.db === chosen.db}
          onchange={() => choose(option.db)}
        />
        <span class="name">{option.label}</span>
        <span class="caption muted">{option.about}</span>
      </label>
    {/each}
  </div>
</div>

<style>
  .first {
    display: grid;
    gap: var(--space-4);
  }
  .intro {
    display: grid;
    gap: 2px;
  }

  .chart {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 104px;
    gap: var(--space-2);
  }
  .wave {
    min-width: 0;
    overflow: hidden;
  }
  svg {
    display: block;
    fill: none;
  }
  .silence {
    stroke: var(--line-strong);
  }
  svg .cut {
    stroke: var(--muff);
  }
  svg .heard,
  .core {
    stroke: var(--ink);
  }
  .core {
    transform: scaleY(var(--kept));
  }
  /* Da barra mais alta até o nome dela. */
  .level {
    stroke-width: 1;
    stroke-dasharray: 2 3;
    opacity: 0.6;
  }
  .level.heard,
  .name-of.heard {
    --at: calc(-1 * var(--kept) * var(--half));
  }
  .level.heard {
    transform: translateY(var(--at));
  }
  /* O miolo, a linha dele e o nome andam juntos. */
  .core,
  .level.heard,
  .name-of.heard {
    transition: transform var(--change) cubic-bezier(0.2, 0.8, 0.2, 1);
  }

  .names {
    position: relative;
  }
  .name-of {
    --at: calc(-1 * var(--half));
    position: absolute;
    top: 50%;
    left: 0;
    transform: translateY(calc(var(--at) - 50%));
    font: 400 12px/18px var(--font-sans);
    white-space: nowrap;
  }
  .name-of b {
    display: inline-block;
    min-width: 2ch;
    margin-right: 2px;
    font: 500 15px/18px var(--font-mono);
    font-variant-numeric: tabular-nums;
  }
  .name-of.cut {
    color: var(--muff-ink);
  }

  .options {
    --gap: var(--space-1);
    position: relative;
    isolation: isolate;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--gap);
    padding: var(--gap);
    border-radius: calc(var(--radius-sm) + var(--gap));
    background: var(--control-track);
  }
  /* O anel corre por cima das teclas, sem esconder o que está escrito nelas. */
  .ring {
    z-index: 1;
    position: absolute;
    inset: var(--gap) auto var(--gap) var(--gap);
    width: calc((100% - 4 * var(--gap)) / 3);
    border-radius: var(--radius-sm);
    box-shadow: inset 0 0 0 2px var(--muff-ink);
    pointer-events: none;
    transform: translateX(calc(var(--at) * (100% + var(--gap))));
    transition: transform 0.3s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .option {
    display: grid;
    padding: 11px 14px 13px;
  }
  .option:has(input:checked) {
    --face: var(--control-on);
  }
  .option:has(input:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .name {
    font-weight: 600;
  }
</style>
