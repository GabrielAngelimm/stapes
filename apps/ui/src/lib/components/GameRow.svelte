<!-- Uma linha por jogo: capa, nome, quando foi aberto e o volume em que ele toca. -->
<script lang="ts">
  import { describeWhen, startLine } from "../format";
  import { gameVolume } from "../levels";
  import type { RecentGame } from "../protocol";
  import Cover from "./Cover.svelte";
  import VolumeReadout from "./VolumeReadout.svelte";

  let { game }: { game: RecentGame } = $props();

  const volume = $derived(gameVolume(game));
  const when = $derived(startLine(describeWhen(game.lastSeenMs, Date.now())));
</script>

<div class="st-row">
  <Cover game={game.game} title={game.title} art={game.art} />
  <div class="text">
    <div class="st-row__name">{game.title}</div>
    <div class="st-row__meta">{volume ? when : `${when}, ainda sem medição`}</div>
  </div>
  <VolumeReadout {volume} />
</div>

<style>
  .text {
    min-width: 0;
  }
</style>
