<!--
  O medidor do app, do tamanho da janela: cada luz é um número do volume. O som do jogo entra pela esquerda,
  e o que passa da linha do jogador acende em amarelo, porque é o que o Stapes tira. Os números andam em cima
  das luzes: onde o jogo toca, e onde tocaria sozinho.
-->
<script lang="ts">
  import { cubicInOut, cubicOut } from "svelte/easing";
  import { Tween, prefersReducedMotion } from "svelte/motion";

  import LevelMeter from "../../lib/components/LevelMeter.svelte";
  import Slider from "../../lib/components/Slider.svelte";
  import { LEVEL_MAX, YOUR_VOLUME, firstOpeningExample, toLevel, toLufs } from "../../lib/levels";
  import { fade } from "../../lib/motion";
  import type { SceneSound } from "../../lib/scene.svelte";

  interface Props {
    /** O que as luzes contam: um jogo alto, o volume do jogador ou um jogo novo. */
    story: "loud" | "volume" | "first";
    /** O volume do jogo alto, sozinho. */
    loudnessLufs: number;
    /** O volume do jogador, de 0 a 100. */
    level: number;
    /** Ele está arrastando: as luzes acompanham na hora. */
    dragging: boolean;
    blindShieldDb: number;
    /** A cena que o jogador ouve agora: as luzes dançam com ela. */
    sound: SceneSound | null;
    /** O jogo acabou de abrir, e o som dele ainda vai chegar. */
    arriving: boolean;
    oninput: (level: number) => void;
    oncommit: (level: number) => void;
  }
  let { story, loudnessLufs, level, dragging, blindShieldDb, sound, arriving, oninput, oncommit }: Props = $props();

  /** Quando o som do jogo chega, e quanto leva até o volume dele. */
  const ARRIVAL = { delay: 650, duration: 1300 } as const;
  /** Um jogo novo fica neste volume por um tempo, e depois vai para o do jogador. */
  const OPENING_MS = 1700;
  /** Mais perto que isto, um número ficaria em cima do outro. */
  const APART = 9;

  /** Um jogo novo e alto demais: o volume dele, aquele em que ele abre e o que ganha depois de medido. */
  const fresh = $derived(firstOpeningExample(blindShieldDb, toLufs(level)));
  const original = $derived(story === "first" ? fresh.original : Math.round(toLevel(loudnessLufs)));

  /** Um jogo novo acabou de ser medido. Escolher outra proteção o abre de novo. */
  let known = $state(false);
  $effect(() => {
    void blindShieldDb;
    known = false;
    if (story !== "first") return;
    const timer = setTimeout(() => (known = true), OPENING_MS);
    return () => clearTimeout(timer);
  });

  // svelte-ignore state_referenced_locally
  const alone = new Tween(arriving ? 0 : original, { easing: cubicOut });
  // svelte-ignore state_referenced_locally
  const played = new Tween(level, { easing: cubicInOut });
  const still = $derived(prefersReducedMotion.current);
  $effect(() => void alone.set(original, still ? { duration: 0 } : ARRIVAL));
  $effect(() => {
    const to = story === "volume" ? level : story === "loud" ? Math.min(original, level) : known ? fresh.measured : fresh.opening;
    void played.set(to, { duration: still || dragging ? 0 : known ? 1100 : 420 });
  });

  const heard = $derived(story === "volume" ? played.current : Math.min(alone.current, played.current));
  const caption = $derived(
    story === "volume" ? "seu volume" : story === "loud" ? "com o Stapes" : known ? "depois de medido" : "ao abrir",
  );
</script>

<div class="wall" class:choosing={story === "volume"} style:--level={level / LEVEL_MAX}>
  <div class="numbers" aria-hidden="true">
    <span class="mark" style:left="{heard}%"><b>{Math.round(heard)}</b><span>{caption}</span></span>
    <span class="mark gain" class:near={sound !== null || alone.current - heard < APART} style:left="{alone.current}%">
      <b>{Math.round(alone.current)}</b><span>sem o Stapes</span>
    </span>
  </div>
  <div class="lights">
    <LevelMeter
      inputLufs={sound?.inputLufs ?? toLufs(alone.current)}
      outputLufs={sound?.outputLufs ?? toLufs(Math.min(alone.current, heard))}
      referenceLufs={toLufs(level)}
      segments={LEVEL_MAX}
      labelled={story !== "volume"}
    />
  </div>
  {#if story === "volume"}
    <div class="fader" in:fade>
      <Slider
        value={level}
        range={YOUR_VOLUME}
        scale={{ min: 0, max: LEVEL_MAX }}
        labelledby="welcome-title"
        valuetext={(value) => `Seu volume ${value}`}
        {oninput}
        {oncommit}
      />
    </div>
  {/if}
</div>

<style>
  .wall {
    --behind: var(--ground);
    --lights: clamp(64px, 12vh, 104px);
    position: relative;
    display: grid;
    grid-template-rows: 62px var(--lights) 36px;
  }
  .numbers {
    position: relative;
  }
  .mark {
    position: absolute;
    bottom: 14px;
    display: grid;
    justify-items: center;
    transform: translateX(-50%);
    color: var(--ink-muted);
    font: 500 12px/16px var(--font-sans);
    white-space: nowrap;
    transition: opacity 0.24s;
  }
  .mark b {
    color: var(--ink);
    font: 640 40px/32px var(--font-display);
    font-stretch: 112%;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.03em;
  }
  .mark.gain,
  .mark.gain b {
    color: var(--muff-ink);
  }
  .near {
    opacity: 0;
  }
  .lights :global(.st-meter) {
    --gap: 3px;
    height: var(--lights);
  }
  .lights :global(.st-meter__ref) {
    top: -9px;
    bottom: -9px;
    box-shadow: 0 0 0 3px var(--behind);
  }
  .choosing .lights :global(.st-meter__ref) {
    bottom: -18px;
  }
  .lights :global(.st-meter__label) {
    margin-top: 12px;
  }
  /* O controle fica embaixo das luzes, e arrastar em cima delas também vale. */
  .fader {
    position: absolute;
    inset: auto 0 0;
  }
  .fader :global(.st-slider)::after {
    content: "";
    position: absolute;
    inset: calc(-1 * var(--lights) - 8px) 0 0;
  }
  .fader :global(.st-cap) {
    z-index: 1;
  }
</style>
