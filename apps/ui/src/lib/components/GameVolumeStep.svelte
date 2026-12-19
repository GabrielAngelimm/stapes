<!--
  "Volume deste jogo": o número anda de 5 em 5, como o de uma TV, e para também no volume que o
  jogo teria sozinho. Nunca passa do volume original dele. A linha está sempre lá, com a mesma
  altura, até antes da medição: o que muda é só a nota embaixo do nome.
-->
<script lang="ts">
  import { formatLevel } from "../format";
  import { gainFor, gameStops, isAdjusted, toLevel, type GameStop } from "../levels";
  import Icon from "./Icon.svelte";

  interface Props {
    title: string;
    /** Nulo enquanto o jogo não foi medido. */
    loudnessLufs: number | null;
    adjustmentDb: number;
    referenceLufs: number;
    /** O Stapes nunca baixa este jogo: o número é o dele, e não há o que ajustar. */
    ignored: boolean;
    onchange: (adjustmentDb: number) => void;
  }
  let { title, loudnessLufs, adjustmentDb, referenceLufs, ignored, onchange }: Props = $props();

  /** O volume em que o jogo toca com este ajuste. */
  const playing = (loudness: number, adjustment: number) => loudness + gainFor(loudness, adjustment, referenceLufs);
  const level = $derived(
    loudnessLufs === null ? null : Math.round(toLevel(ignored ? loudnessLufs : playing(loudnessLufs, adjustmentDb))),
  );
  const stops = $derived(ignored || loudnessLufs === null ? [] : gameStops(loudnessLufs, referenceLufs));
  const lower = $derived(stops.findLast((stop) => level !== null && stop.level < level));
  const higher = $derived(stops.find((stop) => level !== null && stop.level > level));
  const go = (stop: GameStop | undefined) => stop && onchange(stop.adjustmentDb);
</script>

<div class="tune">
  <div class="text">
    <span>Volume deste jogo</span>
    {#if ignored}
      <span class="caption muted">Como está no jogo</span>
    {:else if loudnessLufs === null}
      <span class="caption muted">Depois de medir</span>
    {:else if isAdjusted(adjustmentDb)}
      <button class="st-link caption" type="button" onclick={() => onchange(0)}>Voltar para {formatLevel(playing(loudnessLufs, 0))}</button>
    {:else}
      <span class="caption muted">Automático</span>
    {/if}
  </div>
  <div class="st-step" role="group" aria-label={`Volume de ${title}`}>
    <button type="button" aria-label="Mais baixo" disabled={!lower} onclick={() => go(lower)}><Icon name="minus" /></button>
    <output aria-live="polite">{level ?? "—"}</output>
    <button type="button" aria-label="Mais alto" disabled={!higher} onclick={() => go(higher)}><Icon name="plus" /></button>
  </div>
</div>

<style>
  .tune {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .text {
    display: grid;
    justify-items: start;
  }
</style>
