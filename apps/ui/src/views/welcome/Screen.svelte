<!--
  A tela do computador: um jogo que abre, depois um novo e, no fim, o canto do Windows em que o Stapes fica,
  com o painel aberto. O painel é o do app, com o primeiro jogo: dá para experimentar. Sem a arte de um jogo,
  a tela diz o que abriria ali, em vez de inventar um.
-->
<script lang="ts">
  import Mark from "../../lib/components/Mark.svelte";
  import { gameImage } from "../../lib/image.svelte";
  import { SampleEngine } from "../../lib/sample";
  import Flyout from "../Flyout.svelte";
  import type { Cast } from "./cast";

  interface Props {
    cast: Cast;
    /** O jogo novo, e não o que o Stapes já conhece. */
    isNew: boolean;
    /** Muda quando o jogo abre outra vez. */
    opening: number;
    /** O canto do Windows, com o painel aberto. */
    tray: boolean;
    referenceLufs: number;
  }
  let { cast, isNew, opening, tray, referenceLufs }: Props = $props();

  const art = gameImage(() => (isNew ? cast.unknown : cast.loud)?.art.hero ?? null);

  const ANY_GAME = { game: "exe:jogo.exe", title: "Seu jogo", art: { cover: null, banner: null, hero: null } };
  const demo = $derived.by(() => {
    const { game, title, art } = cast.loud ?? ANY_GAME;
    return new SampleEngine({
      games: [{ game, title, art, loudnessLufs: cast.loudnessLufs }],
      playing: game,
      referenceLufs,
    });
  });
  const now = new Date();
  const time = now.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  const date = now.toLocaleDateString("pt-BR");
</script>

<div class="screen" class:tray>
  {#key `${isNew} ${opening}`}
    {#if art.url}
      <img src={art.url} alt="" decoding="async" onerror={art.fail} />
    {:else}
      <span class="any">{isNew ? "Um jogo novo" : ANY_GAME.title}</span>
    {/if}
  {/key}
  {#if tray}
    <div class="panel"><Flyout engine={demo} visible /></div>
    <div class="taskbar" aria-hidden="true">
      <svg class="st-ico" viewBox="0 0 16 16"><path d="m4.5 9.8 3.5-3.6 3.5 3.6" /></svg>
      <span class="stapes"><Mark size={18} plate="muff" /></span>
      <svg class="st-ico" viewBox="0 0 16 16">
        <path d="M1.8 6.4a8.8 8.8 0 0 1 12.4 0M4 8.8a5.7 5.7 0 0 1 8 0M6.1 11.1a2.7 2.7 0 0 1 3.8 0" />
      </svg>
      <svg class="st-ico" viewBox="0 0 16 16"><path d="M2.2 6.2h2.2L7.8 3.2v9.6L4.4 9.8H2.2zM10.4 6a3 3 0 0 1 0 4M12.3 4a5.8 5.8 0 0 1 0 8" /></svg>
      <span class="clock"><span>{time}</span><span>{date}</span></span>
    </div>
  {/if}
</div>

<style>
  .screen {
    position: relative;
    min-height: 0;
    border-radius: var(--radius-md);
    background: #0a0c0e;
    box-shadow: var(--shadow-float);
    overflow: hidden;
  }
  img,
  .any {
    position: absolute;
    inset: 0;
    animation: launch 0.6s cubic-bezier(0.2, 0.8, 0.2, 1) 0.2s backwards;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: filter 0.4s;
  }
  .any {
    display: grid;
    place-items: center;
    background: radial-gradient(80% 90% at 50% 45%, #262b30, transparent);
    color: #ece7dd;
    font: 640 clamp(30px, 4vw, 48px) / 1 var(--font-display);
    font-stretch: 125%;
    letter-spacing: -0.025em;
  }
  /* Atrás do painel, o centro da arte anda para o lado que sobra. */
  .tray img {
    object-position: 66% 50%;
    filter: brightness(0.5);
  }
  .tray .any {
    visibility: hidden;
  }
  @keyframes launch {
    from {
      opacity: 0;
      transform: scale(0.94);
    }
  }
  /* O painel sobe do ícone, por cima do jogo. */
  .panel {
    position: absolute;
    right: 12px;
    bottom: 60px;
    animation: rise 0.42s cubic-bezier(0.2, 0.8, 0.2, 1) 0.24s backwards;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(36px);
    }
  }
  /* Numa janela baixa, a tela inteira diminui: o painel continua cabendo nela, com a barra. */
  @media (height < 680px) {
    .panel,
    .taskbar {
      zoom: 0.84;
    }
  }
  .taskbar {
    position: absolute;
    inset: auto 0 0;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-3);
    height: 48px;
    padding-right: var(--space-4);
    background: var(--surface);
    border-top: 1px solid var(--line);
  }
  .stapes {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: var(--radius-sm);
    background: var(--control-hover);
    box-shadow: inset 0 0 0 2px var(--muff-ink);
  }
  .clock {
    display: grid;
    justify-items: end;
    font: 400 12px/16px var(--font-sans);
    font-variant-numeric: tabular-nums;
  }
</style>
