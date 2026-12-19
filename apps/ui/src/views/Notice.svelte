<!--
  O aviso de abertura: aparece quando um jogo abre o áudio, diz o que o Stapes fez e some.
  Nunca tem botão e nunca pega o foco do jogo. Entra pela direita, como os avisos do Windows, e o
  medidor conta a história: o som do jogo chega inteiro e o Stapes tira o excesso, de cima para baixo.
-->
<script lang="ts">
  import Cover from "../lib/components/Cover.svelte";
  import LevelMeter from "../lib/components/LevelMeter.svelte";
  import VolumeReadout from "../lib/components/VolumeReadout.svelte";
  import { gameVolume } from "../lib/levels";
  import type { SessionView } from "../lib/protocol";

  interface Props {
    session: SessionView;
    referenceLufs: number;
    /** O aviso está saindo da tela. */
    leaving: boolean;
  }
  let { session, referenceLufs, leaving }: Props = $props();

  const volume = $derived(gameVolume(session));
  const message = $derived.by(() => {
    if (!volume) return "Começa baixo até ser medido";
    return volume.lowered ? "Baixado antes do primeiro som" : "Fica como está";
  });
</script>

<div class="st-toast st-slide" class:leaving role="status" aria-live="polite">
  <div class="st-toast__top">
    <Cover game={session.game} title={session.title} art={session.art} />
    <div class="text">
      <div class="st-row__name">{session.title}</div>
      <p class="what">{message}</p>
    </div>
    {#if volume}<VolumeReadout {volume} />{/if}
  </div>
  {#if session.loudnessLufs !== null}
    <LevelMeter
      inputLufs={session.loudnessLufs}
      outputLufs={session.loudnessLufs + session.gainDb}
      {referenceLufs}
    />
  {/if}
</div>

<style>
  .leaving {
    animation: st-leave 0.16s ease-in both;
  }
  .st-toast :global(.st-meter i.cut) {
    animation: cut 0.3s ease-out calc(0.3s + (var(--input) - var(--s)) * 18ms) backwards;
  }
  @keyframes cut {
    from {
      background-color: var(--ink);
    }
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
  .st-toast :global(.st-volume) {
    font-size: 18px;
  }
</style>
