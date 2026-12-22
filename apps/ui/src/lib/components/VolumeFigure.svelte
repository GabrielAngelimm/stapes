<!--
  O lugar do volume de um jogo: o número dele ou, enquanto o Stapes o mede, o progresso. Os dois têm a mesma
  altura, e nada em volta se mexe. Quando a medição termina, o número sobe no lugar dela.
-->
<script lang="ts">
  import { UNMEASURED } from "../format";
  import type { Game } from "../game";
  import { gameVolume } from "../levels";
  import { rise } from "../motion";
  import MeasureProgress from "./MeasureProgress.svelte";
  import VolumeReadout from "./VolumeReadout.svelte";

  let { game }: { game: Game } = $props();

  const volume = $derived(gameVolume(game));
</script>

<div class="st-figure" class:measuring={game.measuring}>
  {#if game.measuring}
    <MeasureProgress {...game.measuring} />
  {:else if volume}
    <div in:rise><VolumeReadout {volume} large /></div>
  {:else}
    <span class="heading muted">{UNMEASURED}</span>
  {/if}
</div>
