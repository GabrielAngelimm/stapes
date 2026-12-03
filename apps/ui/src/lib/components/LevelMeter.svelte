<!--
  O medidor que explica o produto: osso é o som que sai, amarelo é o que o Stapes cortou,
  o entalhe é a referência. Só desenha o que o motor mediu; não anima por enfeite.
-->
<script lang="ts">
  import { METER_CEILING, METER_FLOOR, formatLufs, formatLufsNumber, meterPosition } from "../format";

  interface Props {
    inputLufs: number;
    outputLufs: number;
    referenceLufs: number;
    large?: boolean;
    showScale?: boolean;
  }
  let { inputLufs, outputLufs, referenceLufs, large = false, showScale = false }: Props = $props();
</script>

<div>
  <div
    class="st-meter"
    class:st-meter--lg={large}
    style:--in={meterPosition(inputLufs)}
    style:--out={meterPosition(outputLufs)}
    style:--ref={meterPosition(referenceLufs)}
    role="meter"
    aria-valuemin={METER_FLOOR}
    aria-valuemax={METER_CEILING}
    aria-valuenow={Math.round(outputLufs)}
    aria-label={`Saída ${formatLufs(outputLufs)}, referência ${formatLufs(referenceLufs)}`}
  >
    <div class="st-meter__bar"></div>
    <div class="st-meter__ref"></div>
  </div>
  {#if showScale}
    <div class="st-scale readout-sm" aria-hidden="true">
      <span>{formatLufsNumber(METER_FLOOR)}</span><span>{formatLufsNumber(referenceLufs)} ref.</span><span>{formatLufsNumber(METER_CEILING)}</span>
    </div>
  {/if}
</div>
