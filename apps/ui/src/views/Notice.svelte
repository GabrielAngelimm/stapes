<!--
  O aviso de abertura: aparece quando um jogo abre o áudio, diz o que o Stapes fez e some.
  Nunca tem botão e nunca pega o foco do jogo.
-->
<script lang="ts">
  import Cover from "../lib/components/Cover.svelte";
  import LevelMeter from "../lib/components/LevelMeter.svelte";
  import { formatGain } from "../lib/format";
  import { isCut } from "../lib/levels";
  import type { SessionView } from "../lib/protocol";

  interface Props {
    session: SessionView;
    referenceLufs: number;
    /** O aviso está saindo da tela. */
    leaving: boolean;
  }
  let { session, referenceLufs, leaving }: Props = $props();

  const known = $derived(session.loudnessLufs !== null);
  const message = $derived(known ? "Ajustado antes do primeiro som" : "Começa baixo até ser medido");
  const cut = $derived(isCut(session.gainDb));
</script>

<div class="st-toast st-rise" class:leaving role="status" aria-live="polite">
  <div class="st-toast__top">
    <Cover game={session.game} title={session.title} art={session.art} />
    <div class="text">
      <div class="st-row__name">{session.title}</div>
      <p class="what">{message}</p>
    </div>
    <span class="readout gain-value" class:gain={cut} class:muted={!cut}>{formatGain(session.gainDb)}</span>
  </div>
  {#if known && session.loudnessLufs !== null}
    <LevelMeter
      inputLufs={session.loudnessLufs}
      outputLufs={session.loudnessLufs + session.gainDb}
      {referenceLufs}
    />
  {/if}
</div>

<style>
  .leaving {
    opacity: 0;
    transition: opacity 0.16s;
  }
  .text {
    min-width: 0;
  }
  .what {
    margin: 0;
    color: var(--ink-muted);
    font-size: 12px;
    line-height: 16px;
  }
  .gain-value {
    font-size: 18px;
  }
</style>
