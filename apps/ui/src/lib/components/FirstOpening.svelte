<!--
  "Proteção na primeira vez": um desenho só, que muda com a opção. O som de um jogo alto demais
  atravessa a cena. Osso é o que o jogador ouve, amarelo é o que o Stapes tira, e o canal no meio é
  o volume dele. Passar o mouse por uma opção já mostra o que ela faz.
-->
<script lang="ts">
  import { formatLevel } from "../format";
  import { EXAMPLE_S, FIRST_OPENING, MEASURING_S, firstOpening, firstOpeningExample, toLevel } from "../levels";

  interface Props {
    blindShieldDb: number;
    referenceLufs: number;
    onchange: (db: number) => void;
  }
  let { blindShieldDb, referenceLufs, onchange }: Props = $props();

  /** Largura de uma barra do som mais o vão, em pixels inteiros para todas saírem iguais. */
  const PITCH = 6;

  type Option = (typeof FIRST_OPENING)[number];
  const chosen = $derived(firstOpening(blindShieldDb));
  let pointed = $state<Option | null>(null);
  const shown = $derived(pointed ?? chosen);

  let width = $state(0);
  const bars = $derived(firstOpeningExample(shown.db, referenceLufs, Math.floor(width / PITCH)));
  const [opening] = $derived(firstOpeningExample(shown.db, referenceLufs, 1));
  const share = (level: number) => `${(100 * level) / (opening?.original ?? level)}%`;

  /** As batidas do som: em que barra caem e com que força. A sequência recomeça a cada `LOOP` barras. */
  const HITS = [[0, 1], [15, 0.72], [23, 0.94], [46, 1], [54, 0.7], [61, 0.88], [84, 1], [101, 0.8]] as const;
  const LOOP = 118;

  /** A força do som em uma barra, de 0 a 1: cada batida chega de uma vez e some aos poucos. */
  function loudnessAt(bar: number): number {
    const at = bar % LOOP;
    const [start, force] = HITS.findLast(([hit]) => hit <= at) ?? HITS[0];
    const tail = Math.exp((start - at) / 11);
    const grain = start === at ? 0 : Math.abs(Math.sin(bar * 2.13));
    return force * (0.2 + 0.8 * tail) * (1 - 0.38 * grain);
  }
</script>

<div class="instrument">
  <div class="options" role="radiogroup" aria-label="Proteção na primeira vez">
    {#each FIRST_OPENING as option (option.db)}
      <label class="option" onpointerenter={() => (pointed = option)} onpointerleave={() => (pointed = null)}>
        <input
          class="st-radio"
          type="radio"
          name="first-opening"
          checked={option === chosen}
          onchange={() => onchange(option.db)}
        />
        <span class="heading">{option.label}</span>
        <span class="caption">{option.about}</span>
      </label>
    {/each}
  </div>

  <div class="scene" style:--measuring={MEASURING_S / EXAMPLE_S}>
    <div class="yours caption" aria-hidden="true" style:height={share(toLevel(referenceLufs))}>
      <span>Seu volume {formatLevel(referenceLufs)}</span>
    </div>
    <div class="wave" aria-hidden="true" bind:clientWidth={width}>
      {#each bars as bar, index (index)}
        <i class="cut" style:height={`${100 * loudnessAt(index)}%`} style:--bar={index}><i class="out" style:height={share(bar.playing)}></i></i>
      {/each}
    </div>
    <div class="time" aria-hidden="true">
      {#each { length: MEASURING_S }}<i></i>{/each}
    </div>
    <p class="caption now">Um jogo de volume {opening?.original} abre em <strong>{opening?.playing}</strong> enquanto é medido</p>
    <p class="caption later">Depois, toca no seu volume</p>
  </div>
</div>

<style>
  .instrument {
    padding: var(--space-2);
    border-radius: var(--radius-md);
    background: var(--ground);
  }

  .options {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-1);
  }
  .option {
    position: relative;
    display: grid;
    align-content: start;
    gap: 2px;
    padding: 10px var(--space-3);
    border-radius: var(--radius-sm);
    color: var(--ink-muted);
    transition:
      background-color 0.12s,
      color 0.12s;
  }
  .option:hover {
    color: var(--ink);
  }
  .option:has(input:checked) {
    background: var(--surface-raised);
  }
  .option:has(input:checked) .heading {
    color: var(--ink);
  }
  .option:has(input:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .option .caption {
    color: var(--ink-muted);
    text-wrap: balance;
  }

  .scene {
    --gutter: 112px;
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, calc((100% - var(--gutter)) * var(--measuring))) minmax(0, 1fr);
    padding: var(--space-4) var(--space-3) var(--space-1);
  }
  .wave,
  .yours {
    grid-area: 1 / 1 / 2 / 3;
    align-self: center;
  }
  .wave {
    display: flex;
    align-items: center;
    gap: 3px;
    height: 104px;
    margin-right: var(--gutter);
  }
  .cut {
    flex: none;
    display: grid;
    align-items: center;
    width: 3px;
    border-radius: 1px;
    background: var(--muff);
  }
  /* A mudança corre pelo som, do começo para o fim. */
  .out {
    background: var(--ink);
    transition: height 0.24s cubic-bezier(0.2, 0.8, 0.2, 1) calc(var(--bar) * 1.2ms);
  }
  .yours {
    display: grid;
    align-items: center;
    justify-items: end;
    margin-inline: calc(-1 * var(--space-6) + var(--space-1));
    padding-right: calc(var(--space-6) - var(--space-1));
    background: var(--surface-raised);
    color: var(--ink);
    white-space: nowrap;
  }

  /* O mesmo traço por segundo do progresso da medição. */
  .time {
    grid-column: 1;
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    gap: 2px;
    height: 2px;
    margin-top: var(--space-3);
  }
  .time i {
    background: var(--line-strong);
  }
  .now,
  .later {
    margin-top: 6px;
    color: var(--ink-muted);
  }
  .now {
    grid-column: 1;
  }
  .now strong {
    color: var(--muff-ink);
    font-weight: 600;
  }
</style>
