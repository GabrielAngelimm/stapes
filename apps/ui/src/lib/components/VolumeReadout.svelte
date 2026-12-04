<!--
  O volume de um jogo: `87 → 47` quando o Stapes o baixa (amarelo é o volume em que ele toca),
  ou só `22` quando ele fica como está.
-->
<script lang="ts">
  import type { GameVolume } from "../levels";
  import Icon from "./Icon.svelte";

  let { volume, large = false }: { volume: GameVolume | null; large?: boolean } = $props();
</script>

<span class="st-volume" class:st-volume--lg={large}>
  {#if !volume}
    <span class="muted" aria-label="Ainda sem medição">—</span>
  {:else if volume.lowered}
    <span class="sr">De</span>
    <span class="muted">{volume.original}</span>
    <Icon name="arrow" /><span class="sr">para</span>
    <span class="gain">{volume.playing}</span>
  {:else}
    <span class:muted={!large}>{volume.playing}</span>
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
