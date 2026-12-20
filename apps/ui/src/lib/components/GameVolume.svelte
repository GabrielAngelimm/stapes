<!--
  O volume de um jogo e o controle dele, numa peça só: o medidor é o trilho, e a capa de fader fica
  onde o jogo toca. Dá para arrastar, usar as teclas − e + ou o teclado. Ele anda de 5 em 5, para
  também no volume que o jogo teria sozinho, e nunca passa do original. Durante a medição, o
  progresso ocupa o lugar do número que ela vai dar: nada em volta se mexe.
-->
<script lang="ts">
  import {
    LEVEL_MAX,
    gainFor,
    gameStops,
    gameVolume,
    isSameAdjustment,
    nearestStop,
    toLevel,
    type GameStop,
  } from "../levels";
  import type { SessionState } from "../protocol";
  import Icon from "./Icon.svelte";
  import LevelMeter from "./LevelMeter.svelte";
  import MeasureProgress from "./MeasureProgress.svelte";
  import VolumeReadout from "./VolumeReadout.svelte";

  interface Props {
    title: string;
    /** Nulo enquanto o jogo não foi medido. */
    loudnessLufs: number | null;
    /** O que o Stapes tira do jogo agora. */
    gainDb: number;
    adjustmentDb: number;
    referenceLufs: number;
    /** O Stapes nunca baixa este jogo: o volume é o dele, e não há o que ajustar. */
    ignored: boolean;
    measuring: Extract<SessionState, { kind: "measuring" }> | null;
    /** O som de agora, para um jogo aberto. Sem ele, o medidor mostra o volume conhecido. */
    live?: { inputLufs: number; outputLufs: number };
    onchange: (adjustmentDb: number) => void;
  }
  let { title, loudnessLufs, gainDb, adjustmentDb, referenceLufs, ignored, measuring, live, onchange }: Props = $props();

  /** O ajuste que o jogador escolheu agora, até o motor confirmar: a capa não espera por ele. */
  let wanted = $state<number | null>(null);
  let dragging = $state(false);
  const applied = $derived(adjustmentDb);
  $effect(() => {
    void applied;
    void referenceLufs;
    wanted = null;
  });

  const adjustment = $derived(wanted ?? applied);
  const gain = $derived(wanted === null || loudnessLufs === null ? gainDb : gainFor(loudnessLufs, wanted, referenceLufs));
  const volume = $derived(gameVolume({ loudnessLufs, gainDb: gain }));
  const known = $derived({
    inputLufs: loudnessLufs,
    outputLufs: loudnessLufs === null ? null : loudnessLufs + gain,
  });

  const stops = $derived(ignored || loudnessLufs === null ? [] : gameStops(loudnessLufs, referenceLufs));
  /** Onde a capa está: a parada do ajuste escolhido. */
  const at = $derived(stops.findIndex((stop) => isSameAdjustment(stop.adjustmentDb, adjustment)));
  const level = $derived(
    loudnessLufs === null ? 0 : toLevel(loudnessLufs + gainFor(loudnessLufs, adjustment, referenceLufs)),
  );
  const lower = $derived(at >= 0 ? stops[at - 1] : stops.findLast((stop) => stop.level < level));
  const higher = $derived(at >= 0 ? stops[at + 1] : stops.find((stop) => stop.level > level));

  function pick(stop: GameStop | undefined) {
    if (!stop) return;
    if (isSameAdjustment(stop.adjustmentDb, applied)) {
      wanted = null;
      return;
    }
    wanted = stop.adjustmentDb;
    onchange(stop.adjustmentDb);
  }

  function under(event: PointerEvent): GameStop | undefined {
    const rail = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return nearestStop(stops, ((event.clientX - rail.left) / rail.width) * LEVEL_MAX);
  }
  function down(event: PointerEvent) {
    dragging = true;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    move(event);
  }
  function move(event: PointerEvent) {
    if (dragging) wanted = under(event)?.adjustmentDb ?? null;
  }
  function up(event: PointerEvent) {
    if (!dragging) return;
    dragging = false;
    pick(under(event));
  }
  function onkeydown(event: KeyboardEvent) {
    const next =
      event.key === "ArrowRight" || event.key === "ArrowUp"
        ? higher
        : event.key === "ArrowLeft" || event.key === "ArrowDown"
          ? lower
          : event.key === "Home"
            ? stops[0]
            : event.key === "End"
              ? stops.at(-1)
              : null;
    if (next === null) return;
    event.preventDefault();
    pick(next);
  }
</script>

<div class="game-volume">
  <div class="top">
    <div class="st-figure" class:wide={measuring}>
      {#if measuring}
        <MeasureProgress {...measuring} />
      {:else if volume}
        <VolumeReadout {volume} large />
      {:else}
        <span class="heading muted">Ainda sem medição</span>
      {/if}
    </div>
    {#if stops.length > 0}
      <div class="keys" role="group" aria-label={`Volume de ${title}`}>
        <button class="st-btn st-btn--icon" type="button" aria-label="Mais baixo" disabled={!lower} onclick={() => pick(lower)}>
          <Icon name="minus" />
        </button>
        <button class="st-btn st-btn--icon" type="button" aria-label="Mais alto" disabled={!higher} onclick={() => pick(higher)}>
          <Icon name="plus" />
        </button>
      </div>
    {/if}
  </div>
  <div class="scale" class:dragging>
    <LevelMeter {...live ?? known} {referenceLufs} large labelled />
    {#if stops.length > 0}
      <div
        class="rail"
        role="presentation"
        onpointerdown={down}
        onpointermove={move}
        onpointerup={up}
        onpointercancel={up}
      >
        <button
          class="st-cap"
          type="button"
          role="slider"
          aria-label={`Volume de ${title}`}
          aria-valuemin={0}
          aria-valuemax={LEVEL_MAX}
          aria-valuenow={Math.round(level)}
          style:left="{(100 * level) / LEVEL_MAX}%"
          {onkeydown}
        ></button>
      </div>
    {/if}
  </div>
</div>

<style>
  .game-volume {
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
  .wide {
    flex: 1;
  }
  .keys {
    display: flex;
    gap: var(--space-1);
  }
  .scale {
    position: relative;
  }
  /* A área de arrastar cobre o medidor e a altura da capa, e não o nome embaixo dele. */
  .rail {
    position: absolute;
    inset: -6px 0 auto;
    height: 28px;
    cursor: pointer;
    touch-action: none;
  }
  .rail .st-cap {
    transition: left 0.24s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .dragging .st-cap {
    transition-duration: 0.06s;
  }
</style>
