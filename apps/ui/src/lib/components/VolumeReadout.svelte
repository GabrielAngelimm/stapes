<!--
  O volume de um jogo: `87 → 47` quando o Stapes o baixa (amarelo é o volume em que ele toca),
  ou só `22` quando ele fica como está. O grande conta até o número novo; os das listas trocam na
  hora, para acompanhar quem arrasta.
-->
<script lang="ts">
  import { cubicOut } from "svelte/easing";
  import { Tween, prefersReducedMotion } from "svelte/motion";

  import type { GameVolume } from "../levels";
  import Icon from "./Icon.svelte";

  let { volume, large = false }: { volume: GameVolume | null; large?: boolean } = $props();

  // svelte-ignore state_referenced_locally
  const counted = new Tween(volume?.playing ?? 0, { easing: cubicOut });
  $effect(() => {
    if (volume) void counted.set(volume.playing, { duration: large && !prefersReducedMotion.current ? 240 : 0 });
  });
  const playing = $derived(large ? Math.round(counted.current) : volume?.playing);
</script>

<span class="st-volume" class:st-volume--lg={large}>
  {#if !volume}
    <span class="muted" aria-label="Ainda sem medição">—</span>
  {:else if volume.lowered}
    <span class="sr">De</span>
    <span class="muted">{volume.original}</span>
    <Icon name="arrow" /><span class="sr">para</span>
    <span class="gain">{playing}</span>
  {:else}
    <span class:muted={!large}>{playing}</span>
  {/if}
</span>

<style>
  /* Só para leitores de tela: a seta vira palavra. */
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
