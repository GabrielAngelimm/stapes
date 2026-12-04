<!--
  O medidor que explica o produto, de 0 a 100: osso é o som que sai, amarelo é o que o Stapes
  tirou, o entalhe é o volume do jogador. Só desenha o que o motor mediu.
-->
<script lang="ts">
  import { formatLevel } from "../format";
  import { LEVEL_MAX, METER_SEGMENTS, meterSegments, toLevel } from "../levels";

  interface Props {
    inputLufs: number;
    outputLufs: number;
    referenceLufs: number;
    large?: boolean;
    /** Escreve embaixo o que o entalhe é. */
    labelled?: boolean;
  }
  let { inputLufs, outputLufs, referenceLufs, large = false, labelled = false }: Props = $props();

  const input = $derived(meterSegments(inputLufs));
  const output = $derived(meterSegments(outputLufs));
</script>

<div style:--ref={meterSegments(referenceLufs) / METER_SEGMENTS}>
  <div
    class="st-meter"
    class:st-meter--lg={large}
    role="meter"
    aria-valuemin={0}
    aria-valuemax={LEVEL_MAX}
    aria-valuenow={Math.round(toLevel(outputLufs))}
    aria-label={`Volume do jogo. O seu é ${formatLevel(referenceLufs)}`}
  >
    {#each { length: METER_SEGMENTS }, segment}
      <i class:out={segment < output} class:cut={segment >= output && segment < input}></i>
    {/each}
    <div class="st-meter__ref"></div>
  </div>
  {#if labelled}
    <div class="st-meter__label caption" aria-hidden="true">
      <span>Seu volume <span class="num">{formatLevel(referenceLufs)}</span></span>
    </div>
  {/if}
</div>
