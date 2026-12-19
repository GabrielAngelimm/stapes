<!--
  "Proteção na primeira vez": o medidor do painel como ele fica quando um jogo alto demais abre
  pela primeira vez. Leve, Médio e Forte são pontos da escala, e escolher um é levar o som até ele.
  Osso é o que o jogador ouve, amarelo é o que o Stapes tira, e o entalhe é o volume dele. Passar o
  mouse por uma opção, ou pelo medidor, já mostra o que ela faz. Ao abrir, o som chega inteiro e o
  Stapes tira o excesso, como no aviso de abertura.
-->
<script lang="ts">
  import { cubicOut } from "svelte/easing";
  import { Tween, prefersReducedMotion } from "svelte/motion";

  import { FIRST_OPENING, LEVEL_MAX, METER_SEGMENTS, firstOpening, firstOpeningExample, toLevel } from "../levels";
  import VolumeReadout from "./VolumeReadout.svelte";

  interface Props {
    blindShieldDb: number;
    referenceLufs: number;
    onchange: (db: number) => void;
  }
  let { blindShieldDb, referenceLufs, onchange }: Props = $props();

  type Option = (typeof FIRST_OPENING)[number];
  /** Na ordem da escala, do mais baixo ao mais alto. As setas do teclado andam nesta ordem. */
  const STOPS = [...FIRST_OPENING].sort((a, b) => a.db - b.db);

  const chosen = $derived(firstOpening(blindShieldDb));
  let pointed = $state<Option | null>(null);
  const shown = $derived(pointed ?? chosen);
  const example = $derived(firstOpeningExample(shown.db));
  /** O número acompanha o medidor: ao abrir, desce do volume do jogo até onde ele abre. */
  const playing = new Tween(firstOpeningExample(0).original, { easing: cubicOut });
  let first = true;
  $effect(() => {
    const target = example.playing;
    const still = prefersReducedMotion.current;
    void playing.set(target, first ? { delay: 260, duration: still ? 0 : 640 } : { duration: still ? 0 : 360 });
    first = false;
  });

  /** Largura de um segmento mais o vão, a mesma do medidor do painel. Mais largo, o medidor ganha segmentos. */
  const PITCH = 8;
  let width = $state(0);
  const segments = $derived(Math.max(METER_SEGMENTS, Math.round(width / PITCH)));
  /** Quantos segmentos do medidor um número da escala acende. */
  const lit = (level: number) => Math.round((level / LEVEL_MAX) * segments);
  /** Onde um número cai no medidor, de 0 a 1: no vão depois do último segmento que ele acende. */
  const at = (level: number) => lit(level) / segments;

  let meter = $state<HTMLElement | null>(null);
  /** A opção mais perto do ponteiro, no medidor. */
  function nearest(event: MouseEvent): Option {
    const box = meter?.getBoundingClientRect();
    const level = box ? ((event.clientX - box.left) / box.width) * LEVEL_MAX : 0;
    const distance = (option: Option) => Math.abs(firstOpeningExample(option.db).playing - level);
    return STOPS.reduce((best, option) => (distance(option) < distance(best) ? option : best));
  }
</script>

<div class="first" role="presentation" onpointerleave={() => (pointed = null)}>
  <div class="read">
    <VolumeReadout volume={{ ...example, playing: Math.round(playing.current) }} large />
    <p class="caption muted">{shown.about}</p>
  </div>

  <div class="instrument" style:--ref={at(toLevel(referenceLufs))}>
    <div class="stops" role="radiogroup" aria-label="Proteção na primeira vez">
      {#each STOPS as option (option.db)}
        <label
          class="stop"
          class:on={option === shown}
          class:chosen={option === chosen}
          style:--at={at(firstOpeningExample(option.db).playing)}
          onpointerenter={() => (pointed = option)}
        >
          <input
            class="st-radio"
            type="radio"
            name="first-opening"
            checked={option === chosen}
            onchange={() => onchange(option.db)}
          />
          {option.label}
        </label>
      {/each}
    </div>

    <!-- O teclado e os leitores de tela usam as opções acima; o medidor é o atalho do mouse. -->
    <div
      class="meter"
      style:--open={at(example.playing)}
      style:--loud={at(example.original)}
      bind:this={meter}
      bind:clientWidth={width}
      role="presentation"
      onpointermove={(event) => (pointed = nearest(event))}
      onclick={(event) => onchange(nearest(event).db)}
    >
      <div class="st-meter st-meter--lg">
        {#each { length: segments }, index}
          <i class:cut={index < lit(example.original)}></i>
        {/each}
      </div>
      <div class="st-meter st-meter--lg heard">
        {#each { length: segments }}<i></i>{/each}
      </div>
      <div class="st-meter__ref"></div>
    </div>
    <div class="st-meter__label caption" aria-hidden="true"><span>Seu volume</span></div>
  </div>
</div>

<style>
  .first {
    display: grid;
    grid-template-columns: 184px minmax(0, 1fr);
    gap: var(--space-8);
    align-items: end;
  }
  .read {
    display: grid;
    gap: 6px;
  }

  .instrument {
    position: relative;
  }
  .stops {
    position: relative;
    height: 30px;
  }
  /* Cada opção fica em cima do ponto da escala em que o jogo abre, com um traço até o medidor. */
  .stop {
    position: absolute;
    bottom: 0;
    left: calc(var(--at) * (100% + 2px) - 1px);
    display: grid;
    justify-items: center;
    gap: 4px;
    padding: 0 6px;
    border-radius: var(--radius-xs);
    color: var(--ink-muted);
    font: 500 13px/18px var(--font-sans);
    transform: translateX(-50%);
    transition: color 0.16s;
  }
  .stop::after {
    content: "";
    width: 2px;
    height: 6px;
    border-radius: 1px;
    background: var(--line-strong);
    transition: background-color 0.16s;
  }
  .stop:hover,
  .stop.on {
    color: var(--ink);
  }
  /* A escolhida continua marcada enquanto o mouse mostra outra. */
  .stop.chosen {
    font-weight: 650;
  }
  .stop.on::after {
    background: var(--ink);
  }
  .stop:has(input:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }

  .meter {
    position: relative;
    margin-top: 2px;
    cursor: pointer;
  }
  /* O que o jogador ouve, por cima do que o Stapes tira: a borda corre pelo medidor até a opção. */
  .heard {
    position: absolute;
    inset: 0;
    clip-path: inset(0 calc(100% - var(--open) * (100% + 2px) + 1px) 0 0);
    transition: clip-path 0.42s cubic-bezier(0.2, 0.8, 0.2, 1);
    animation: cut 0.64s cubic-bezier(0.2, 0.8, 0.2, 1) 0.26s backwards;
  }
  @keyframes cut {
    from {
      clip-path: inset(0 calc(100% - var(--loud) * (100% + 2px) + 1px) 0 0);
    }
  }
  .heard i {
    background: var(--ink);
  }
  .st-meter__ref {
    z-index: 1;
  }
</style>
