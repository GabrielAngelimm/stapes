<!--
  "Proteção na primeira vez": o volume de um jogo alto, do silêncio até depois de medido. A linha osso
  é o que o jogador ouve, e o amarelo em cima dela é o que o Stapes tira. Escolher uma opção só muda a
  altura em que o jogo abre: onde ele acaba é sempre o volume do jogador.
-->
<script lang="ts">
  import { cubicOut } from "svelte/easing";
  import { Tween, prefersReducedMotion } from "svelte/motion";

  import { firstOpeningExample } from "../levels";
  import { Optimistic } from "../optimistic.svelte";
  import StrengthKeys from "./StrengthKeys.svelte";

  interface Props {
    /** O id do título, que também dá nome à seção em volta. */
    titleId: string;
    blindShieldDb: number;
    referenceLufs: number;
    onchange: (db: number) => void;
  }
  let { titleId, blindShieldDb, referenceLufs, onchange }: Props = $props();

  const shield = new Optimistic(() => blindShieldDb);
  const { original, opening, measured } = $derived(firstOpeningExample(shield.current, referenceLufs));

  function choose(db: number) {
    shield.choose(db);
    onchange(db);
  }

  // svelte-ignore state_referenced_locally
  const shown = new Tween(opening, { easing: cubicOut });
  $effect(() => {
    void shown.set(opening, { duration: prefersReducedMotion.current ? 0 : 420 });
  });

  // O desenho, em pixels: mais espaço dá mais tempo e mais altura ao jogo, e não letras maiores.
  /** Embaixo do chão, os nomes dos momentos. Em cima, a folga do jogo mais alto. */
  const UNDER = 23;
  const OVER = 8;
  /** O espaço dos nomes no fim das linhas, e a menor distância entre eles. */
  const NAMES = 116;
  const NAME_GAP = 22;
  /** O jogo abre aqui, e a virada até o volume do jogador leva isto. */
  const START = 44;
  const TURN = 100;
  const CORNER = 8;
  /** A altura dos algarismos do volume em que ele abre, e a folga deles até a linha. */
  const DIGITS = 21;
  const LIFT = 9;

  let width = $state(0);
  let height = $state(0);
  const end = $derived(Math.max(START + TURN, width - NAMES));
  const turn = $derived(START + Math.round((end - START) * 0.62));
  const floor = $derived(height - UNDER);
  const yOf = (level: number) => floor - ((floor - OVER) * level) / original;
  const top = $derived(yOf(original));
  const from = $derived(yOf(shown.current));
  const to = $derived(yOf(measured));
  /** Com pouco amarelo em cima da linha, o número fica no meio dele, sem encostar no pontilhado. */
  const base = $derived(from - Math.min(LIFT, (from - top - DIGITS) / 2));

  /** Da abertura em diante, a partir de `x = START`. */
  const heard = $derived(
    `V${from + CORNER}Q${START} ${from} ${START + CORNER} ${from}H${turn}` +
      `C${turn + TURN / 2} ${from} ${turn + TURN / 2} ${to} ${turn + TURN} ${to}H${end}`,
  );
  const line = $derived(`M0 ${floor}H${START - CORNER}Q${START} ${floor} ${START} ${floor - CORNER}${heard}`);

  const id = $props.id();
</script>

<div class="first">
  <div class="intro">
    <h2 class="heading" id={titleId}>Proteção na primeira vez</h2>
    <p class="caption muted">Um jogo novo abre mais baixo até o Stapes medir o volume dele.</p>
  </div>

  <div class="chart" bind:clientWidth={width} bind:clientHeight={height}>
    <svg
      {width}
      {height}
      role="img"
      aria-label="Um jogo de volume {original} abre em {opening} e, depois de medido, vai para {measured}."
    >
      <defs>
        <linearGradient id="{id}-cut" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1={top} y2={floor}>
          <stop stop-color="var(--muff)" stop-opacity="0.26" />
          <stop offset="1" stop-color="var(--muff)" stop-opacity="0" />
        </linearGradient>
        <linearGradient id="{id}-heard" x1="0" x2="0" y1="0" y2="1">
          <stop stop-color="var(--ink)" stop-opacity="0.16" />
          <stop offset="1" stop-color="var(--ink)" stop-opacity="0" />
        </linearGradient>
      </defs>

      <path fill="url(#{id}-cut)" d="M{START} {top}{heard}V{top}z" />
      <path fill="url(#{id}-heard)" d="M{START} {floor}{heard}V{floor}z" />
      <path class="floor" d="M{START} {floor}H{end}" />
      <path class="cut" d="M{START} {from}V{top}H{end}" />
      <path class="heard" d={line} />
      <circle cx={end} cy={to} r="4" />

      <text class="level" x={START + 14} y={base}>{Math.round(shown.current)}</text>
      <text class="opening" x={START + 58} y={base}>ao abrir</text>

      <text class="without" x={end + 14} y={top + 5}><tspan class="number">{original}</tspan> sem o Stapes</text>
      <text x={end + 14} y={Math.max(to, top + NAME_GAP) + 5}>
        <tspan class="number">{measured}</tspan>
        {measured < original ? "seu volume" : "volume dele"}
      </text>

      <text x={START} y={height - 5}>O jogo abre</text>
      <path class="tick" d="M{turn} {floor - 3}v6" />
      <text x={turn} y={height - 5} text-anchor="middle">Medido</text>
    </svg>
  </div>

  <StrengthKeys blindShieldDb={shield.current} labelledby={titleId} onchoose={choose} />
</div>

<style>
  /* O desenho fica com a altura que sobra. Numa janela baixa, ele cede um pouco, para a página caber sem rolar. */
  .first {
    display: grid;
    grid-template-rows: auto minmax(clamp(112px, 17vh, 140px), 1fr) auto;
    gap: var(--space-4);
  }
  .intro {
    display: grid;
    gap: 2px;
  }

  .chart {
    position: relative;
    min-width: 0;
    overflow: hidden;
  }
  svg[role="img"] {
    position: absolute;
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
  .opening {
    fill: var(--ink-soft);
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
</style>
