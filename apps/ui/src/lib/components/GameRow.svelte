<!-- Uma linha por jogo: capa, nome, origem do perfil e o ganho aplicado. -->
<script lang="ts">
  import { formatGain } from "../format";
  import { isCut } from "../levels";
  import Cover from "./Cover.svelte";

  interface Props {
    game: string;
    title: string;
    meta: string;
    gainDb: number;
  }
  let { game, title, meta, gainDb }: Props = $props();
  const cut = $derived(isCut(gainDb));
</script>

<div class="st-row">
  <Cover {game} {title} />
  <div class="text">
    <div class="st-row__name">{title}</div>
    <div class="st-row__meta">{meta}</div>
  </div>
  <div class="st-row__gain" class:gain={cut} class:muted={!cut}>{formatGain(gainDb)}</div>
</div>

<style>
  .text {
    min-width: 0;
  }
</style>
