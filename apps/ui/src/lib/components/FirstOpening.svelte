<!--
  "Proteção na primeira vez": o som de um jogo alto abrindo, com o que o Stapes tira dele. A onda
  inteira é o jogo, as pontas amarelas são o que some, e o miolo osso é o que o jogador ouve.
  Embaixo, as três opções são botões lado a lado, e o anel amarelo corre até a escolhida. Escolher
  uma faz a onda encolher do começo ao fim, como o som passando pela proteção.
-->
<script lang="ts">
  import { cubicOut } from "svelte/easing";
  import { Tween, prefersReducedMotion } from "svelte/motion";

  import { FIRST_OPENING, firstOpening, firstOpeningExample } from "../levels";
  import { waveOf } from "../wave";
  import VolumeReadout from "./VolumeReadout.svelte";

  interface Props {
    blindShieldDb: number;
    onchange: (db: number) => void;
  }
  let { blindShieldDb, onchange }: Props = $props();

  const chosen = $derived(firstOpening(blindShieldDb));
  const example = $derived(firstOpeningExample(chosen.db));

  /** O número acompanha a onda: ao abrir, desce do volume do jogo até onde ele abre. */
  const playing = new Tween(firstOpeningExample(0).original, { easing: cubicOut });
  $effect(() => {
    void playing.set(example.playing, { duration: prefersReducedMotion.current ? 0 : 700 });
  });

  /** Largura de uma barra mais o vão. Uma janela mais larga mostra mais som, e não barras mais gordas. */
  const PITCH = 8;
  let width = $state(0);
  const wave = $derived(waveOf(Math.floor(width / PITCH)));
</script>

<div class="first">
  <div class="top">
    <div class="intro">
      <h2 class="heading" id="g-first">Proteção na primeira vez</h2>
      <p class="caption muted">Um jogo novo abre mais baixo até o Stapes medir o volume dele.</p>
    </div>
    <div class="example">
      <VolumeReadout volume={{ ...example, playing: Math.round(playing.current) }} large />
      <span class="caption muted">Exemplo de um jogo alto</span>
    </div>
  </div>

  <div class="wave" style:--keep={example.playing / example.original} bind:clientWidth={width} aria-hidden="true">
    {#each wave as height, index (index)}
      <i style:--i={index} style:height="{height * 100}%"></i>
    {/each}
  </div>

  <div class="options" role="radiogroup" aria-labelledby="g-first" style:--at={FIRST_OPENING.findIndex(({ db }) => db === chosen.db)}>
    <span class="ring" aria-hidden="true"></span>
    {#each FIRST_OPENING as option (option.db)}
      <label class="option">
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
    gap: var(--space-4);
  }
  .top {
    display: flex;
    justify-content: space-between;
    gap: var(--space-6);
  }
  .intro {
    display: grid;
    align-content: start;
    gap: 2px;
  }
  .example {
    flex: none;
    display: grid;
    justify-items: end;
    gap: 2px;
  }

  .wave {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 96px;
    overflow: hidden;
  }
  /* Cada barra é o som do jogo num instante. O miolo é o que sobra dele: a mesma onda, menor. */
  .wave i {
    position: relative;
    flex: none;
    width: 4px;
    border-radius: 2px;
    background: var(--muff);
    animation: arrive 0.4s cubic-bezier(0.2, 0.8, 0.2, 1) calc(var(--i) * 3ms) backwards;
  }
  .wave i::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: 2px;
    background: var(--ink);
    transform: scaleY(var(--keep));
    transition: transform 0.36s cubic-bezier(0.2, 0.8, 0.2, 1) calc(var(--i) * 4ms);
    animation: protect 0.5s cubic-bezier(0.2, 0.8, 0.2, 1) calc(0.2s + var(--i) * 4ms) backwards;
  }
  @keyframes arrive {
    from {
      transform: scaleY(0);
    }
  }
  @keyframes protect {
    from {
      transform: scaleY(1);
    }
  }

  .options {
    --gap: var(--space-1);
    position: relative;
    isolation: isolate;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--gap);
    padding: var(--gap);
    border-radius: var(--radius-md);
    background: var(--control-track);
  }
  /* Três camadas: o fundo de cada botão, o anel, e os textos. Assim o anel corre por cima dos
     botões sem esconder o que está escrito. */
  .ring {
    z-index: 1;
    position: absolute;
    inset: var(--gap) auto var(--gap) var(--gap);
    width: calc((100% - 4 * var(--gap)) / 3);
    border-radius: var(--radius-sm);
    background: var(--control-on);
    box-shadow: inset 0 0 0 2px var(--muff-ink);
    transform: translateX(calc(var(--at) * (100% + var(--gap))));
    transition: transform 0.36s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .option {
    position: relative;
    display: grid;
    padding: 10px 14px;
    border-radius: var(--radius-sm);
  }
  .option::before {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: var(--control);
    box-shadow: inset 0 0 0 1px var(--control-edge);
    transition: background-color 0.14s;
  }
  .option:hover::before {
    background: var(--control-hover);
  }
  .option span {
    position: relative;
    z-index: 2;
  }
  .option:has(input:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .name {
    font-weight: 600;
  }
</style>
