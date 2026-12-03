<!-- Uma linha por jogo: capa, nome, quando foi aberto e o ganho em que o Stapes o toca. -->
<script lang="ts">
  import { describeWhen, formatGain, startLine } from "../format";
  import { isCut } from "../levels";
  import type { RecentGame } from "../protocol";
  import Cover from "./Cover.svelte";

  let { game }: { game: RecentGame } = $props();

  const cut = $derived(isCut(game.gainDb));
  const when = $derived(startLine(describeWhen(game.lastSeenMs, Date.now())));
</script>

<div class="st-row">
  <Cover game={game.game} title={game.title} art={game.art} />
  <div class="text">
    <div class="st-row__name">{game.title}</div>
    <div class="st-row__meta">{game.gainDb === null ? `${when}, ainda sem medição` : when}</div>
  </div>
  <div class="st-row__gain" class:gain={cut} class:muted={!cut}>{game.gainDb === null ? "—" : formatGain(game.gainDb)}</div>
</div>

<style>
  .text {
    min-width: 0;
  }
</style>
