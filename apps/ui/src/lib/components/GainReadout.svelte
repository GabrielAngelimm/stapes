<!-- O ganho do jogo em foco, em destaque. Amarelo só quando o Stapes corta. -->
<script lang="ts">
  import { formatGainValue } from "../format";
  import { isCut } from "../levels";

  let { gainDb, note }: { gainDb: number | null; note: string } = $props();
  const cut = $derived(isCut(gainDb));
</script>

<p class="st-gain">
  {#if gainDb === null}
    <span class="readout-lg muted">—</span>
  {:else}
    <span class="readout-lg" class:gain={cut} class:muted={!cut}>{formatGainValue(gainDb)}</span>
    <span class="st-gain__unit">dB</span>
  {/if}
  <span class="caption muted">{note}</span>
</p>
