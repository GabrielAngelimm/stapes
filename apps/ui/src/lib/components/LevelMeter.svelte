<!--
  O medidor que explica o produto, de 0 a 100: osso é o som que sai, amarelo é o que o Stapes
  tirou, o entalhe é o volume do jogador. Só desenha o que o motor mediu: sem medição, fica vazio.
-->
<script lang="ts">
  import { formatLevel } from "../format";
  import { LEVEL_MAX, METER_SEGMENTS, meterSegments, toLevel } from "../levels";

  interface Props {
    inputLufs: number | null;
    outputLufs: number | null;
    referenceLufs: number;
    large?: boolean;
    /** Escreve embaixo o que o entalhe é. */
    labelled?: boolean;
    /** Com 100, cada luz é um número do volume. */
    segments?: number;
  }
  let {
    inputLufs: measuredInput,
    outputLufs: measuredOutput,
    referenceLufs,
    large = false,
    labelled = false,
    segments = METER_SEGMENTS,
  }: Props = $props();

  const inputLufs = $derived(measuredInput ?? -Infinity);
  const outputLufs = $derived(measuredOutput ?? -Infinity);
  const input = $derived(meterSegments(inputLufs, segments));
  const output = $derived(meterSegments(outputLufs, segments));
</script>

<div style:--ref={meterSegments(referenceLufs, segments) / segments}>
  <div
    class="st-meter"
    class:st-meter--lg={large}
    style:--input={input}
    role="meter"
    aria-valuemin={0}
    aria-valuemax={LEVEL_MAX}
    aria-valuenow={Math.round(toLevel(outputLufs))}
    aria-label={`Volume do jogo. O seu é ${formatLevel(referenceLufs)}`}
  >
    {#each { length: segments }, segment}
      <i class:out={segment < output} class:cut={segment >= output && segment < input} style:--s={segment}></i>
    {/each}
    <div class="st-meter__ref"></div>
  </div>
  {#if labelled}
    <div class="st-meter__label caption" aria-hidden="true">
      <span>Seu volume</span>
    </div>
  {/if}
</div>
