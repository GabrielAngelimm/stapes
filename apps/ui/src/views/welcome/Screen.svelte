<!--
  A tela do computador: um jogo que abre, depois um novo e, no fim, o canto do Windows em que o Stapes fica,
  com o painel aberto. O painel é o do app, com o primeiro jogo: dá para experimentar.
-->
<script lang="ts">
  import Mark from "../../lib/components/Mark.svelte";
  import { LOUD_GAME_LUFS } from "../../lib/levels";
  import { SampleEngine } from "../../lib/sample";
  import Flyout from "../Flyout.svelte";
  import newGame from "../../assets/coroa-de-brasa.jpg";
  import cover from "../../assets/ultima-orbita-capa.jpg";
  import knownGame from "../../assets/ultima-orbita.jpg";

  interface Props {
    /** O jogo novo, e não o que o Stapes já conhece. */
    isNew: boolean;
    /** Muda quando o jogo abre outra vez. */
    opening: number;
    /** O canto do Windows, com o painel aberto. */
    tray: boolean;
    referenceLufs: number;
  }
  let { isNew, opening, tray, referenceLufs }: Props = $props();

  const GAME = "exe:ultima-orbita.exe";
  const demo = $derived(
    new SampleEngine({
      games: [{ game: GAME, title: "Última Órbita", loudnessLufs: LOUD_GAME_LUFS, art: { cover, banner: null } }],
      playing: GAME,
      referenceLufs,
    }),
  );
  const now = new Date();
  const time = now.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
  const date = now.toLocaleDateString("pt-BR");
</script>

<div class="screen" class:tray>
  {#key `${isNew} ${opening}`}
    <img src={isNew ? newGame : knownGame} alt="" decoding="async" />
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
  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: filter 0.4s;
    animation: launch 0.6s cubic-bezier(0.2, 0.8, 0.2, 1) 0.2s backwards;
  }
  /* Atrás do painel, só a imagem: o nome do jogo fica de fora. */
  .tray img {
    object-position: 100% 50%;
    filter: brightness(0.5);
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
