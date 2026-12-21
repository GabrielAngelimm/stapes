<!-- O jogo tocando agora, no alto da biblioteca. O cartão inteiro abre o detalhe dele. -->
<script lang="ts">
  import Cover from "../../lib/components/Cover.svelte";
  import LevelMeter from "../../lib/components/LevelMeter.svelte";
  import MeasureProgress from "../../lib/components/MeasureProgress.svelte";
  import VolumeReadout from "../../lib/components/VolumeReadout.svelte";
  import { describeOpenGame } from "../../lib/format";
  import type { Game } from "../../lib/game";
  import { gameImage, openAhead, reveal } from "../../lib/image.svelte";
  import { gameVolume, knownSound, type Sound } from "../../lib/levels";

  interface Props {
    game: Game;
    /** O som de agora. Sem ele, o medidor mostra o volume conhecido. */
    live: Sound | null;
    referenceLufs: number;
    /** `art` é a arte do cartão, que voa até o detalhe. */
    onopen: (art: HTMLElement | null) => void;
  }
  let { game, live, referenceLufs, onopen }: Props = $props();

  const banner = gameImage(() => [game.art.banner]);

  let card = $state<HTMLElement>();
  let width = $state(0);
  /** A arte na forma que cabe na página agora. */
  const shownArt = () =>
    [...(card?.querySelectorAll<HTMLElement>(".now-art, .st-cover") ?? [])].find((art) => art.offsetWidth > 0) ?? null;
</script>

<section
  class="now"
  aria-label={`Tocando agora: ${game.title}`}
  onpointerenter={() => openAhead(game.art.banner)}
  bind:this={card}
  bind:clientWidth={width}
>
  {#if banner.url}
    {#key banner.url}
      <img class="now-art st-reveal" src={banner.url} alt="" decoding="async" use:reveal onerror={banner.fail} />
    {/key}
  {/if}
  <div class="now-cover" class:alone={!banner.url}>
    <Cover game={game.game} title={game.title} art={game.art} large />
  </div>
  <div class="now-body" data-glide>
    <div class="now-top">
      <div class="who">
        <!-- A área do botão cobre o cartão todo. -->
        <button class="heading name" type="button" onclick={() => onopen(shownArt())}>{game.title}</button>
        <span class="caption muted">{describeOpenGame(game, referenceLufs)}</span>
      </div>
      <!-- A medição ocupa o lugar do número que ela vai dar: o cartão nunca muda de altura. -->
      <div class="st-figure" class:measuring={game.measuring}>
        {#if game.measuring}<MeasureProgress {...game.measuring} />{:else}<VolumeReadout volume={gameVolume(game)} large />{/if}
      </div>
    </div>
    <div class="meter">
      <!-- Alinhado com as barras da lista, ele mostra cada número, como elas. -->
      <LevelMeter sound={live ?? knownSound(game)} {referenceLufs} fine={width >= 1200} large labelled />
    </div>
  </div>
</section>

<style>
  .now {
    --behind: var(--surface-raised);
    --art: 272px;
    position: relative;
    flex: none;
    display: flex;
    background: var(--surface-raised);
    border-radius: var(--radius-md);
    overflow: hidden;
  }
  /* Enquanto a gaveta anda, quem recorta é a própria transição, na largura de cada instante. */
  :global(:root:active-view-transition-type(open, close)) .now {
    overflow: visible;
  }
  /* O texto desliza por trás da arte, e não por cima. */
  .now-art,
  .now-cover {
    position: relative;
    z-index: 1;
    pointer-events: none;
  }
  .now-art {
    flex: none;
    width: var(--art);
    min-height: 127px;
    object-fit: cover;
  }
  .now-cover {
    display: none;
    align-self: center;
    padding: var(--space-4) 0 var(--space-4) var(--space-4);
  }
  /* A capa tem a altura do que está escrito ao lado dela. */
  .now-cover :global(.st-cover) {
    width: 64px;
    height: 96px;
  }
  .now-cover.alone {
    display: block;
  }
  .now-body {
    flex: 1;
    min-width: 0;
    display: grid;
    align-content: center;
    gap: var(--space-4);
    padding: var(--space-4);
  }
  .now-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
  }
  .who {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .measuring {
    flex: none;
    width: 200px;
  }
  .name {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .name::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: var(--radius-md);
    transition: box-shadow 0.14s;
  }
  .now:hover .name::after {
    box-shadow: inset 0 0 0 1px var(--line-strong);
  }
  .name:focus-visible {
    outline: none;
  }
  .name:focus-visible::after {
    box-shadow: inset 0 0 0 2px var(--focus);
  }
  /* Numa janela larga, o medidor fica em cima das barras da lista, na mesma escala, e o nome e o volume,
     entre ele e a arte. */
  @container page (width >= 1200px) {
    .now {
      --bars: calc(var(--name) + var(--state) + 2 * var(--space-4));
    }
    .meter {
      position: absolute;
      top: 50%;
      left: var(--bars);
      right: calc(var(--level) + var(--space-4));
      transform: translateY(-50%);
    }
    .now-top {
      display: grid;
      gap: var(--space-2);
      width: calc(var(--bars) - var(--art) - var(--space-4) - var(--space-6));
    }
  }
  /* Com o detalhe aberto não cabe a arte larga: entra a capa, como no painel da bandeja. */
  @container page (width < 680px) {
    .now-art {
      display: none;
    }
    .now-cover {
      display: block;
    }
    .now-body {
      padding-left: 14px;
    }
  }
  @container page (width < 480px) {
    .now-top {
      display: grid;
      grid-template-columns: minmax(0, 1fr);
      gap: 6px;
    }
    .measuring {
      width: auto;
    }
  }
</style>
