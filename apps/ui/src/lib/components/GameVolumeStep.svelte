<!--
  "Volume deste jogo": o número anda de 5 em 5, como o de uma TV, e para também no volume que o
  jogo teria sozinho. Nunca passa do volume original dele.
-->
<script lang="ts">
  import { gainFor, gameStops, toLevel, type GameStop } from "../levels";
  import Icon from "./Icon.svelte";

  interface Props {
    title: string;
    loudnessLufs: number;
    adjustmentDb: number;
    referenceLufs: number;
    onchange: (adjustmentDb: number) => void;
  }
  let { title, loudnessLufs, adjustmentDb, referenceLufs, onchange }: Props = $props();

  const level = $derived(Math.round(toLevel(loudnessLufs + gainFor(loudnessLufs, adjustmentDb, referenceLufs))));
  const stops = $derived(gameStops(loudnessLufs, referenceLufs));
  const lower = $derived(stops.findLast((stop) => stop.level < level));
  const higher = $derived(stops.find((stop) => stop.level > level));
  const go = (stop: GameStop | undefined) => stop && onchange(stop.adjustmentDb);
</script>

<div class="st-step" role="group" aria-label={`Volume de ${title}`}>
  <button type="button" aria-label="Mais baixo" disabled={!lower} onclick={() => go(lower)}><Icon name="minus" /></button>
  <output aria-live="polite">{level}</output>
  <button type="button" aria-label="Mais alto" disabled={!higher} onclick={() => go(higher)}><Icon name="plus" /></button>
</div>
