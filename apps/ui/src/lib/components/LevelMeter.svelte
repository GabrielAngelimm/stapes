<!--
  O medidor que explica o produto: osso é o som que sai, amarelo é o que o Stapes cortou,
  o entalhe é a referência. Cada segmento vale 1 dB. Só desenha o que o motor mediu.
-->
<script lang="ts">
  import { formatLufs, formatLufsNumber } from "../format";
  import { METER_CEILING, METER_FLOOR, METER_SEGMENTS, meterSegments } from "../levels";

  interface Props {
    inputLufs: number;
    outputLufs: number;
    referenceLufs: number;
    large?: boolean;
    showScale?: boolean;
  }
  let { inputLufs, outputLufs, referenceLufs, large = false, showScale = false }: Props = $props();

  const input = $derived(meterSegments(inputLufs));
  const output = $derived(meterSegments(outputLufs));
</script>

<div style:--ref={meterSegments(referenceLufs) / METER_SEGMENTS}>
  <div
    class="st-meter"
    class:st-meter--lg={large}
    role="meter"
    aria-valuemin={METER_FLOOR}
    aria-valuemax={METER_CEILING}
    aria-valuenow={Math.round(outputLufs)}
    aria-label={`Saída ${formatLufs(outputLufs)}, referência ${formatLufs(referenceLufs)}`}
  >
    {#each { length: METER_SEGMENTS }, segment}
      <i class:out={segment < output} class:cut={segment >= output && segment < input}></i>
    {/each}
    <div class="st-meter__ref"></div>
  </div>
  {#if showScale}
    <div class="st-scale readout-sm" aria-hidden="true">
      <span>{formatLufsNumber(METER_FLOOR)}</span>
      <span class="st-scale__ref">{formatLufsNumber(referenceLufs)} ref.</span>
      <span>{formatLufsNumber(METER_CEILING)}</span>
    </div>
  {/if}
</div>
