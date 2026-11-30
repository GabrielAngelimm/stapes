<!-- Uma linha por jogo: capa, nome, origem do perfil e o ganho aplicado. -->
<script lang="ts">
  import { formatGain } from "../format";
  import Cover from "./Cover.svelte";

  interface Props {
    game: string;
    title: string;
    meta: string;
    gainDb: number;
    current?: boolean;
  }
  let { game, title, meta, gainDb, current = false }: Props = $props();
  const cut = $derived(Math.round(gainDb * 10) < 0);
</script>

<div class="st-row" aria-current={current ? "true" : undefined}>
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
