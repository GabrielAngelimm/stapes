<!--
  "Proteção na primeira vez": o volume de um jogo alto, do silêncio até depois de medido. A linha osso
  é o que o jogador ouve, e o amarelo em cima dela é o que o Stapes tira. Escolher uma opção só muda a
  altura em que o jogo abre: onde ele acaba é sempre o volume do jogador.
-->
<script lang="ts">
  import { cubicOut } from "svelte/easing";
  import { Tween, prefersReducedMotion } from "svelte/motion";

  import { FIRST_OPENING, firstOpening, firstOpeningExample } from "../levels";
  import { Optimistic } from "../optimistic.svelte";
  import StrengthSign from "./StrengthSign.svelte";

  interface Props {
    blindShieldDb: number;
    referenceLufs: number;
    onchange: (db: number) => void;
  }
  let { blindShieldDb, referenceLufs, onchange }: Props = $props();

  const shield = new Optimistic(() => blindShieldDb);
  const chosen = $derived(firstOpening(shield.current));
  const { original, opening, measured } = $derived(firstOpeningExample(chosen.db, referenceLufs));

  function choose(db: number) {
    shield.choose(db);
    onchange(db);
  }

  // svelte-ignore state_referenced_locally
  const shown = new Tween(opening, { easing: cubicOut });
  $effect(() => {
    void shown.set(opening, { duration: prefersReducedMotion.current ? 0 : 420 });
  });

  // O desenho, em pixels: uma janela mais larga dá mais tempo ao jogo, e não letras maiores.
  const PER_LEVEL = 1.25;
  const FLOOR = 117;
  const HEIGHT = 140;
  /** O espaço dos nomes no fim das linhas, e a menor distância entre eles. */
  const NAMES = 116;
  const NAME_GAP = 22;
  /** O jogo abre aqui, e a virada até o volume do jogador leva isto. */
  const START = 44;
  const TURN = 100;
  const CORNER = 8;

  let width = $state(0);
  const end = $derived(Math.max(START + TURN, width - NAMES));
  const turn = $derived(START + Math.round((end - START) * 0.62));
  const yOf = (level: number) => FLOOR - level * PER_LEVEL;
  const top = $derived(yOf(original));
  const from = $derived(yOf(shown.current));
  const to = $derived(yOf(measured));

  /** Da abertura em diante, a partir de `x = START`. */
  const heard = $derived(
    `V${from + CORNER}Q${START} ${from} ${START + CORNER} ${from}H${turn}` +
      `C${turn + TURN / 2} ${from} ${turn + TURN / 2} ${to} ${turn + TURN} ${to}H${end}`,
  );
  const line = $derived(`M0 ${FLOOR}H${START - CORNER}Q${START} ${FLOOR} ${START} ${FLOOR - CORNER}${heard}`);

  const id = $props.id();
</script>

<div class="first">
  <div class="intro">
    <h2 class="heading" id="g-first">Proteção na primeira vez</h2>
    <p class="caption muted">Um jogo novo abre mais baixo até o Stapes medir o volume dele.</p>
  </div>

  <div class="chart" bind:clientWidth={width} style:height="{HEIGHT}px">
    <svg
      {width}
      height={HEIGHT}
      role="img"
      aria-label="Um jogo de volume {original} abre em {opening} e, depois de medido, vai para {measured}."
    >
      <defs>
        <linearGradient id="{id}-cut" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1={top} y2={FLOOR}>
          <stop stop-color="var(--muff)" stop-opacity="0.26" />
          <stop offset="1" stop-color="var(--muff)" stop-opacity="0" />
        </linearGradient>
        <linearGradient id="{id}-heard" x1="0" x2="0" y1="0" y2="1">
          <stop stop-color="var(--ink)" stop-opacity="0.16" />
          <stop offset="1" stop-color="var(--ink)" stop-opacity="0" />
        </linearGradient>
      </defs>

      <path fill="url(#{id}-cut)" d="M{START} {top}{heard}V{top}z" />
      <path fill="url(#{id}-heard)" d="M{START} {FLOOR}{heard}V{FLOOR}z" />
      <path class="floor" d="M{START} {FLOOR}H{end}" />
      <path class="cut" d="M{START} {from}V{top}H{end}" />
      <path class="heard" d={line} />
      <circle cx={end} cy={to} r="4" />

      <text class="level" x={START + 14} y={from - 9}>{Math.round(shown.current)}</text>
      <text x={START + 58} y={from - 9}>ao abrir</text>

      <text class="without" x={end + 14} y={top + 5}><tspan class="number">{original}</tspan> sem o Stapes</text>
      <text x={end + 14} y={Math.max(to, top + NAME_GAP) + 5}>
        <tspan class="number">{measured}</tspan>
        {measured < original ? "seu volume" : "volume dele"}
      </text>

      <text x={START} y={HEIGHT - 5}>O jogo abre</text>
      <path class="tick" d="M{turn} {FLOOR - 3}v6" />
      <text x={turn} y={HEIGHT - 5} text-anchor="middle">Medido</text>
    </svg>
  </div>

  <div class="options" role="radiogroup" aria-labelledby="g-first" style:--at={FIRST_OPENING.indexOf(chosen)}>
    <span class="ring" aria-hidden="true"></span>
    {#each FIRST_OPENING as option (option.db)}
      <label class="option st-key">
        <input
          class="st-radio"
          type="radio"
          name="first-opening"
          checked={option === chosen}
          onchange={() => choose(option.db)}
        />
        <StrengthSign strength={option.strength} />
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
    min-width: 0;
    overflow: hidden;
  }
  svg[role="img"] {
    display: block;
    fill: none;
  }
  .floor {
    stroke: var(--line);
  }
  .tick {
    stroke: var(--ink-muted);
  }
  .cut {
    stroke: var(--muff);
    stroke-width: 1.5;
    stroke-dasharray: 2 4;
  }
  .heard {
    stroke: var(--ink);
    stroke-width: 2.5;
  }
  circle {
    fill: var(--ink);
  }
  text {
    fill: var(--ink-muted);
    font: 400 12px var(--font-sans);
  }
  .number,
  .level {
    fill: var(--ink);
    font: 500 15px var(--font-mono);
    font-variant-numeric: tabular-nums;
  }
  .level {
    font-size: 30px;
    letter-spacing: -0.03em;
  }
  .without,
  .without .number {
    fill: var(--muff-ink);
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
    grid-template-columns: auto 1fr;
    column-gap: var(--space-3);
    align-content: center;
    align-items: center;
    padding: 11px 14px 13px;
  }
  .option :global(.st-sign) {
    grid-row: span 2;
    width: 30px;
    height: 30px;
    transition: color 0.2s;
  }
  .option:has(input:checked) {
    --face: var(--control-on);
  }
  .option:has(input:checked) :global(.st-sign) {
    color: var(--muff-ink);
  }
  .option:has(input:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .name {
    font-weight: 600;
  }
</style>
