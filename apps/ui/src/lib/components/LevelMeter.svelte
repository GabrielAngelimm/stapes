<!--
  O medidor que explica o produto, de 0 a 100: osso é o som que sai, amarelo é o que o Stapes
  tirou, o entalhe é o volume do jogador. Só desenha o que o motor mediu: sem medição, fica vazio.
-->
<script lang="ts">
  import { LEVEL_MAX, levelOf, meterSegments, type Sound } from "../levels";

  interface Props {
    sound: Sound | null;
    /** É o som de agora, que muda o tempo todo. */
    live?: boolean;
    referenceLufs: number;
    large?: boolean;
    /** Escreve embaixo o que o entalhe é. */
    labelled?: boolean;
    /** Uma luz para cada número do volume, num medidor largo. */
    fine?: boolean;
  }
  let { sound, live = false, referenceLufs, large = false, labelled = false, fine = false }: Props = $props();

  const segments = $derived(fine ? LEVEL_MAX : 40);
  const input = $derived(sound ? meterSegments(sound.inputLufs, segments) : 0);
  const output = $derived(sound ? meterSegments(sound.outputLufs, segments) : 0);
</script>

<div style:--ref={meterSegments(referenceLufs, segments) / segments}>
  <div
    class="st-meter"
    class:st-meter--lg={large}
    class:st-meter--live={live}
    style:--input={input}
    role="meter"
    aria-valuemin={0}
    aria-valuemax={LEVEL_MAX}
    aria-valuenow={sound ? levelOf(sound.outputLufs) : 0}
    aria-valuetext={sound ? undefined : "Sem medição"}
    aria-label={`Volume do jogo. O seu é ${levelOf(referenceLufs)}`}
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
