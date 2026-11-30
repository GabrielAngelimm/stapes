<!--
  O medidor que explica o produto: osso é o som que sai, amarelo é o que o Stapes cortou,
  o entalhe é a referência. Só desenha o que o motor mediu; não anima por enfeite.
-->
<script lang="ts">
  import { formatLufs, meterPosition } from "../format";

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
    aria-valuemin={-40}
    aria-valuemax={-6}
    aria-valuenow={Math.round(outputLufs)}
    aria-label={`Saída ${formatLufs(outputLufs)}, referência ${formatLufs(referenceLufs)}`}
  >
    <div class="st-meter__bar"></div>
    <div class="st-meter__ref"></div>
  </div>
  {#if showScale}
    <div class="st-scale readout-sm" aria-hidden="true">
      <span>{"−"}40</span><span>{formatLufs(referenceLufs).replace(" LUFS", "")} ref.</span><span>{"−"}6</span>
    </div>
  {/if}
</div>
