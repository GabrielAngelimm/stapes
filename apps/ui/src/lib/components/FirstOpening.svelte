<!--
  "Proteção na primeira vez": o som de um jogo alto abrindo, com o que o Stapes tira dele. As pontas
  amarelas são o que some, o miolo osso é o que o jogador ouve, e cada um tem o nome e o número na
  altura dele, ao lado da onda. Escolher uma opção faz a platina do Stapes passar pelo som: antes
  dela o jogo está como era, depois dela ele já está protegido.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import { cubicOut, linear } from "svelte/easing";
  import { Tween, prefersReducedMotion } from "svelte/motion";

  import { FIRST_OPENING, firstOpening, firstOpeningExample } from "../levels";
  import { HALF, PITCH, STROKE, drawWave, waveOf } from "../wave";

  interface Props {
    blindShieldDb: number;
    onchange: (db: number) => void;
  }
  let { blindShieldDb, onchange }: Props = $props();

  /** Sobra em cima e embaixo para os nomes ao lado das barras mais altas. */
  const MARGIN = 10;
  const HEIGHT = 2 * (HALF + MARGIN);
  /** Que parte da onda muda ao mesmo tempo, enquanto a platina passa. */
  const SPREAD = 0.28;
  const RISE_MS = 620;
  const SWEEP_MS = 820;
  /** Dois nomes mais perto que isso ficariam um em cima do outro. */
  const ROOM = 14;

  const chosen = $derived(firstOpening(blindShieldDb));
  const example = $derived(firstOpeningExample(chosen.db));

  /** Uma janela mais larga mostra mais som, e não barras mais gordas. */
  let width = $state(0);
  const wave = $derived(waveOf(Math.floor(width / PITCH)));
  const loudest = $derived(wave.lastIndexOf(1));

  // Duas passadas da esquerda para a direita, de 0 a 1: o som chegando, uma vez, e a platina.
  const rise = new Tween(0, { easing: linear });
  const sweep = new Tween(0, { easing: linear });
  /** Quanto de uma passada já aconteceu nesta barra. */
  const passed = (progress: number, bar: number) =>
    cubicOut(Math.min(1, Math.max(0, (progress * (1 + SPREAD) - bar / wave.length) / SPREAD)));

  /** A parte do som que sobrava em cada barra antes da escolha, e a que sobra depois. */
  let before = $state.raw<number[]>([]);
  let after = $state.raw(1);
  const keep = (bar: number) => {
    const from = before[bar] ?? 1;
    return from + (after - from) * passed(sweep.current, bar);
  };

  $effect(() => {
    void rise.set(1, { duration: prefersReducedMotion.current ? 0 : RISE_MS });
  });
  $effect(() => {
    const next = example.playing / example.original;
    untrack(() => {
      const still = prefersReducedMotion.current;
      const arriving = rise.current < 1;
      before = wave.map((_, bar) => keep(bar));
      void sweep.set(0, { duration: 0 });
      after = next;
      void sweep.set(1, { duration: still ? 0 : SWEEP_MS, delay: arriving && !still ? RISE_MS * 0.45 : 0 });
    });
  });

  const paths = $derived(drawWave(wave.map((height, bar) => height * passed(rise.current, bar)), keep));
  /** A platina do símbolo do Stapes, no ponto da onda em que ela está passando. */
  const plate = $derived(sweep.current * (1 + SPREAD) * width);
  const kept = $derived(loudest < 0 ? after : keep(loudest));
  const peak = $derived((loudest + 1) * PITCH + 4);
  /** Cada nome surge com o que ele nomeia: o do jogo quando a barra mais alta chega, e o do Stapes
      quando já há espaço entre os dois. */
  const named = $derived(loudest < 0 ? 0 : passed(rise.current, loudest));
  const apart = $derived(Math.min(1, Math.max(0, (HALF * (1 - kept) - ROOM) / 6)));
</script>

<div class="first">
  <div class="intro">
    <h2 class="heading" id="g-first">Proteção na primeira vez</h2>
    <p class="caption muted">Um jogo novo abre mais baixo até o Stapes medir o volume dele.</p>
  </div>

  <div class="chart">
    <div class="wave" bind:clientWidth={width} style:height="{HEIGHT}px">
      <svg {width} height={HEIGHT} viewBox="0 {-HEIGHT / 2} {width} {HEIGHT}" stroke-width={STROKE} aria-hidden="true">
        <path class="level cut" style:--shown={named} d="M{peak} {-HALF}H{width}" />
        <path class="level heard" style:--shown={apart} d="M{peak} {-HALF * kept}H{width}" />
        <path class="cut" d={paths.cut} />
        <path class="heard" d={paths.heard} />
        <rect
          class="plate"
          class:passing={plate > 0 && plate < width}
          x={plate}
          y={-HEIGHT / 2}
          width="4"
          height={HEIGHT}
          rx="2"
        />
      </svg>
    </div>
    <p class="names">
      <span class="name-of cut" style:--shown={named} style:top="{MARGIN}px"><b>{example.original}</b> sem o Stapes</span>
      <span class="name-of heard" style:--shown={apart} style:top="{MARGIN + HALF * (1 - kept)}px">
        <b>{Math.round(example.original * kept)}</b> com o Stapes
      </span>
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
          onchange={() => onchange(option.db)}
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
    gap: var(--space-3);
  }
  .intro {
    display: grid;
    gap: 2px;
  }

  .chart {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 98px;
    gap: var(--space-2);
  }
  .wave {
    min-width: 0;
    overflow: hidden;
  }
  svg {
    display: block;
    fill: none;
    stroke-linecap: round;
  }
  svg .cut {
    stroke: var(--muff);
  }
  svg .heard {
    stroke: var(--ink);
  }
  /* Da barra mais alta até o nome dela. */
  svg .level {
    stroke-width: 1;
    stroke-linecap: butt;
    stroke-dasharray: 2 3;
    opacity: calc(0.6 * var(--shown));
  }
  .plate {
    fill: var(--muff-ink);
    opacity: 0;
    transition: opacity 0.16s;
  }
  .plate.passing {
    opacity: 1;
  }
  .names {
    position: relative;
  }
  .name-of {
    position: absolute;
    left: 0;
    opacity: var(--shown);
    transform: translateY(-50%);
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
    transition: transform 0.36s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .option {
    display: grid;
    padding: 10px 14px 13px;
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
