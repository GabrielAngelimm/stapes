<!--
  O volume de um jogo e o controle dele, numa peça só: o medidor é o trilho, e a capa de fader fica
  onde o jogo toca. As teclas − e + andam de 5 em 5, para chegar logo, e arrastar ou usar as setas do
  teclado anda de 1 em 1, para acertar. Os dois param no volume que o jogo teria sozinho e nunca
  passam do original. Durante a medição, o progresso ocupa o lugar do número que ela vai dar: nada em
  volta se mexe.
-->
<script lang="ts">
  import {
    GAME_STEP,
    LEVEL_MAX,
    gainFor,
    gameStops,
    gameVolume,
    isSameAdjustment,
    limitOf,
    nearestStop,
    neighborStop,
    toLevel,
    type GameStop,
    type Limit,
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
    /** Sem proteção, o volume é o do próprio jogo, e não há o que ajustar. */
    ignored: boolean;
    measuring: Extract<SessionState, { kind: "measuring" }> | null;
    /** O som de agora, para um jogo aberto. Sem ele, o medidor mostra o volume conhecido. */
    live?: { inputLufs: number; outputLufs: number };
    /** O número fica no meio, entre as teclas, como no detalhe de um jogo. */
    centered?: boolean;
    /** Por que o volume não vai além, enquanto quem usa tenta: na tecla apagada ou puxando a capa. */
    limit?: Limit | null;
    onchange: (adjustmentDb: number) => void;
  }
  let { title, loudnessLufs, gainDb, adjustmentDb, referenceLufs, ignored, measuring, live, centered = false, limit = $bindable(null), onchange }: Props = $props();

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

  const stopsOf = (step: number) =>
    ignored || loudnessLufs === null ? [] : gameStops(loudnessLufs, referenceLufs, step);
  const wide = $derived(stopsOf(GAME_STEP.wide));
  const fine = $derived(stopsOf(GAME_STEP.fine));
  const level = $derived(
    loudnessLufs === null ? 0 : toLevel(loudnessLufs + gainFor(loudnessLufs, adjustment, referenceLufs)),
  );
  // Depois do último múltiplo de 5, as teclas ainda vão até a ponta: apagada quer dizer que acabou mesmo.
  const lower = $derived(neighborStop(wide, adjustment, "lower") ?? neighborStop(fine.slice(0, 1), adjustment, "lower"));
  const higher = $derived(neighborStop(wide, adjustment, "higher") ?? neighborStop(fine.slice(-1), adjustment, "higher"));

  type Way = "lower" | "higher";
  /** A tecla sob o mouse ou com o foco, e o lado para onde a capa é puxada além da ponta. */
  let over = $state<Way | null>(null);
  let pulled = $state<Way | null>(null);
  const stuck = $derived(pulled ?? (over === "lower" && !lower ? over : over === "higher" && !higher ? over : null));
  $effect(() => {
    limit = stuck === null || loudnessLufs === null || fine.length === 0 ? null : limitOf(fine, loudnessLufs, stuck);
  });

  function pick(stop: GameStop | undefined) {
    if (!stop) return;
    if (isSameAdjustment(stop.adjustmentDb, applied)) {
      wanted = null;
      return;
    }
    wanted = stop.adjustmentDb;
    onchange(stop.adjustmentDb);
  }

  function levelAt(event: PointerEvent): number {
    const rail = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return ((event.clientX - rail.left) / rail.width) * LEVEL_MAX;
  }
  const under = (event: PointerEvent) => nearestStop(fine, levelAt(event));
  /** Puxar um pouco além da ponta já conta, e encostar nela, não. */
  function beyond(at: number): Way | null {
    const slack = 2;
    if (at > (fine.at(-1)?.level ?? LEVEL_MAX) + slack) return "higher";
    return at < (fine[0]?.level ?? 0) - slack ? "lower" : null;
  }
  function down(event: PointerEvent) {
    dragging = true;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    move(event);
  }
  function move(event: PointerEvent) {
    if (!dragging) return;
    wanted = under(event)?.adjustmentDb ?? null;
    pulled = beyond(levelAt(event));
  }
  function up(event: PointerEvent) {
    if (!dragging) return;
    dragging = false;
    pulled = null;
    pick(under(event));
  }
  /** Como em qualquer controle deslizante: as setas dão o passo fino, e Page Up e Page Down, o largo. */
  function reached(key: string): GameStop | undefined | null {
    switch (key) {
      case "ArrowRight":
      case "ArrowUp":
        return neighborStop(fine, adjustment, "higher");
      case "ArrowLeft":
      case "ArrowDown":
        return neighborStop(fine, adjustment, "lower");
      case "PageUp":
        return higher;
      case "PageDown":
        return lower;
      case "Home":
        return fine[0];
      case "End":
        return fine.at(-1);
      default:
        return null;
    }
  }
  function onkeydown(event: KeyboardEvent) {
    const next = reached(event.key);
    pulled = null;
    if (next === null) return;
    event.preventDefault();
    if (!next) pulled = ["ArrowLeft", "ArrowDown", "PageDown"].includes(event.key) ? "lower" : "higher";
    pick(next);
  }
</script>

<!-- Apagada, a tecla continua no caminho do mouse e do teclado: é por ela que se descobre o motivo. -->
{#snippet key(way: Way, label: string, icon: "minus" | "plus", stop: GameStop | undefined)}
  <button
    class="st-btn st-btn--icon"
    type="button"
    aria-label={label}
    aria-disabled={!stop}
    onclick={() => pick(stop)}
    onpointerenter={() => (over = way)}
    onpointerleave={() => (over = null)}
    onfocus={() => (over = way)}
    onblur={() => (over = null)}
  >
    <Icon name={icon} />
  </button>
{/snippet}

<div class="game-volume" class:centered>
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
    {#if fine.length > 0}
      <div class="keys" role="group" aria-label={`Volume de ${title}`}>
        {@render key("lower", "Mais baixo", "minus", lower)}
        {@render key("higher", "Mais alto", "plus", higher)}
      </div>
    {/if}
  </div>
  <div class="scale" class:dragging>
    <LevelMeter {...live ?? known} {referenceLufs} large labelled />
    {#if fine.length > 0}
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
          onblur={() => (pulled = null)}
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
  .centered .st-figure {
    margin-inline: auto;
  }
  .centered .keys {
    display: contents;
  }
  .centered .keys > :first-child {
    order: -1;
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
