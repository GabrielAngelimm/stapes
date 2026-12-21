<!-- Uma linha por jogo: capa, nome, quando foi aberto e o volume em que ele toca. Clicada, abre o jogo. -->
<script lang="ts">
  import { describeWhen, startLine } from "../format";
  import { gameVolume } from "../levels";
  import type { RecentGame } from "../protocol";
  import Cover from "./Cover.svelte";
  import VolumeReadout from "./VolumeReadout.svelte";

  let { game, onopen }: { game: RecentGame; onopen: () => void } = $props();

  const volume = $derived(gameVolume(game));
  const when = $derived(startLine(describeWhen(game.lastSeenMs, Date.now())));
</script>

<button class="st-row" type="button" onclick={onopen}>
  <Cover game={game.game} title={game.title} art={game.art} />
  <span class="text">
    <span class="st-row__name">{game.title}</span>
    <span class="st-row__meta">{volume ? when : `${when}, ainda sem medição`}</span>
  </span>
  <VolumeReadout {volume} />
</button>

<style>
  .text {
    display: grid;
    min-width: 0;
  }
</style>
