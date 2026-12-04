<!--
  "Proteção na primeira vez": cada opção mostra, segundo a segundo, como um jogo alto demais abre
  com ela. As cores são as do medidor: osso é o que sai, amarelo é o que o Stapes tira.
-->
<script lang="ts">
  import { formatLevel } from "../format";
  import { FIRST_OPENING, MEASURING_S, firstOpening, firstOpeningExample, toLevel } from "../levels";
  import VolumeReadout from "./VolumeReadout.svelte";

  interface Props {
    blindShieldDb: number;
    referenceLufs: number;
    onchange: (db: number) => void;
  }
  let { blindShieldDb, referenceLufs, onchange }: Props = $props();

  const chosen = $derived(firstOpening(blindShieldDb));
  const options = $derived(
    FIRST_OPENING.map((option) => ({ ...option, seconds: firstOpeningExample(option.db, referenceLufs) })),
  );
  /** O volume do jogo do exemplo: a altura toda do gráfico. */
  const original = $derived(options[0]?.seconds[0]?.original ?? 0);
  const share = (level: number) => `${(100 * level) / original}%`;
</script>

<div class="options" role="radiogroup" aria-label="Proteção na primeira vez">
  {#each options as option (option.db)}
    <label class="st-choice">
      <input
        type="radio"
        name="first-opening"
        checked={option.db === chosen.db}
        onchange={() => onchange(option.db)}
      />
      <span class="name">
        <span class="heading">{option.label}</span>
        <VolumeReadout volume={option.seconds[0] ?? null} />
      </span>
      <span class="chart" style:--yours={share(toLevel(referenceLufs))} aria-hidden="true">
        {#each option.seconds as second, index (index)}
          <i class="cut"><i class="out" style:height={share(second.playing)}></i></i>
        {/each}
        <i class="yours"></i>
      </span>
      <span class="time caption muted" aria-hidden="true">
        <span>Primeiros {MEASURING_S} s</span>
        <span>Depois</span>
      </span>
      <span class="about">{option.about}</span>
    </label>
  {/each}
</div>

<div class="key caption muted">
  <p>O exemplo é um jogo de {original}, alto demais.</p>
  <ul>
    <li><i class="out"></i>O que você ouve</li>
    <li><i class="cut"></i>O que o Stapes tira</li>
    <li><i class="yours"></i>Seu volume, {formatLevel(referenceLufs)}</li>
  </ul>
</div>

<style>
  .options {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-3);
  }
  .st-choice {
    align-content: start;
  }
  .name {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .chart {
    position: relative;
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    gap: 2px;
    height: 64px;
  }
  .chart .cut {
    display: flex;
    align-items: end;
    border-radius: 1px;
    overflow: hidden;
  }
  .chart .out {
    width: 100%;
  }
  .chart .yours {
    position: absolute;
    inset: auto -4px calc(var(--yours) - 1px);
    height: 2px;
  }
  .time {
    display: flex;
    justify-content: space-between;
    margin-block: calc(-1 * var(--space-1));
  }
  .out {
    background: var(--ink);
  }
  /* O som tirado fica esmaecido: o que importa comparar é o que sobra, e a linha. */
  .cut {
    background: color-mix(in srgb, var(--muff) 36%, var(--behind));
  }
  .yours {
    background: var(--muff-ink);
  }

  .key,
  .key ul {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-4);
  }
  .key {
    justify-content: space-between;
  }
  .key ul {
    padding: 0;
    list-style: none;
  }
  .key li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .key i {
    width: 10px;
    height: 10px;
    border-radius: 1px;
  }
  .key .yours {
    height: 2px;
  }
</style>
