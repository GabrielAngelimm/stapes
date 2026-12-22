<!--
  Os jogos da biblioteca, um por linha: o que o Stapes faz com cada um e o volume em que ele toca. O volume
  do jogador é uma linha só, do nome dela no cabeçalho até o último jogo.
-->
<script lang="ts">
  import { tick, type Snippet } from "svelte";

  import Cover from "../../lib/components/Cover.svelte";
  import LevelBar from "../../lib/components/LevelBar.svelte";
  import StateSign from "../../lib/components/StateSign.svelte";
  import { UNMEASURED, describeChange } from "../../lib/format";
  import type { LibraryEntry } from "../../lib/game";
  import { openAhead } from "../../lib/image.svelte";
  import { LEVEL_MAX, isMeasured, levelOf, settledVolume, toLevel } from "../../lib/levels";
  import { describeState } from "../../lib/library";
  import { fade, rearrange } from "../../lib/motion";
  import type { GameKey } from "../../lib/protocol";

  interface Props {
    games: LibraryEntry[];
    referenceLufs: number;
    selected: GameKey | null;
    /** `cover` é a capa clicada, que voa até o detalhe. */
    onselect: (game: GameKey, cover?: HTMLElement | null) => void;
    /** O que dizer quando a lista está vazia. */
    children: Snippet;
  }
  let { games, referenceLufs, selected, onselect, children }: Props = $props();

  let list = $state<HTMLElement>();
  // Filtrar, buscar ou um jogo que abre: as linhas andam até o lugar novo.
  $effect.pre(() => {
    void games;
    if (list) void tick().then(rearrange(list));
  });

  /** A última linha que teve o foco. */
  let reached = $state<GameKey | null>(null);
  /** A única linha em que o Tab entra: a do jogo aberto, a última que teve o foco ou a primeira. */
  const entrance = $derived(
    [selected, reached].find((wanted) => games.some(({ game }) => game === wanted)) ?? games[0]?.game,
  );

  /** As setas andam pela lista, a partir da linha com o foco. Com o detalhe aberto, ele acompanha. */
  function walk(event: KeyboardEvent) {
    const from = event.target instanceof HTMLElement ? event.target.dataset.game : undefined;
    const at = games.findIndex(({ game }) => game === from);
    const last = games.length - 1;
    const steps: Record<string, number> = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: last };
    const step = steps[event.key];
    if (step === undefined) return;
    event.preventDefault();
    const next = games[Math.max(0, Math.min(last, step))];
    if (!next) return;
    list?.querySelector<HTMLElement>(`[data-game="${CSS.escape(next.game)}"]`)?.focus();
    if (selected !== null) onselect(next.game);
  }
  const pick = (game: GameKey, row: HTMLElement) => onselect(game, row.querySelector<HTMLElement>(".st-cover"));
</script>

<div class="table" style:--ref={toLevel(referenceLufs) / LEVEL_MAX}>
  <div class="th label" aria-hidden="true">
    <span>Jogo</span>
    <span class="state" data-glide>Estado</span>
    <span class="yours" data-glide="stretch"><span>Seu volume <b>{levelOf(referenceLufs)}</b></span></span>
    <span class="volume" data-glide>Volume</span>
  </div>
  <div class="rows st-scroll" role="listbox" aria-label="Jogos" tabindex="-1" bind:this={list} onkeydown={walk}>
    {#each games as game (game.game)}
      {@const state = describeState(game, referenceLufs)}
      {@const volume = game.isGame && isMeasured(game) ? settledVolume(game, referenceLufs) : null}
      <div
        class="tr st-hit"
        in:fade
        role="option"
        aria-selected={game.game === selected}
        tabindex={game.game === entrance ? 0 : -1}
        data-game={game.game}
        onpointerenter={() => openAhead(game.art.banner)}
        onfocus={() => (reached = game.game)}
        onclick={({ currentTarget }) => pick(game.game, currentTarget)}
        onkeydown={(event) => {
          if (event.key !== "Enter" && event.key !== " ") return;
          event.preventDefault();
          pick(game.game, event.currentTarget);
        }}
      >
        <span class="cell-name">
          <Cover game={game.game} title={game.title} art={game.art} lazy />
          <span class="st-row__name">{game.title}</span>
        </span>
        <span class="cell-state" data-glide>
          <StateSign sign={state.sign} />
          <span class="lines">
            <span class="doing">{state.text}</span>
            <span class="about">{state.about}</span>
          </span>
        </span>
        <span class="cell-bar" data-glide="stretch"><LevelBar {volume} /></span>
        <span class="cell-volume" data-glide>
          {#if volume}
            <span class="level" class:gain={volume.lowered} in:fade>{volume.playing}</span>
            <span class="about" in:fade>{describeChange(volume)}</span>
          {:else}
            <span class="about" aria-label={UNMEASURED}>—</span>
          {/if}
        </span>
      </div>
    {:else}
      <p class="none body muted">{@render children()}</p>
    {/each}
  </div>
</div>

<style>
  .table {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-height: 0;
    flex: 1;
  }
  /* Cada coluna tem o tamanho do que diz, e o resto é das barras: numa janela larga, elas mostram melhor a
     diferença entre os jogos, e o estado continua perto do nome. */
  .th,
  .tr {
    --columns: minmax(0, var(--name)) var(--state) minmax(27cqw, 1fr) var(--volume);
    display: grid;
    grid-template-columns: var(--columns);
    gap: var(--space-4);
    align-items: center;
  }
  .th {
    height: 28px;
    border-bottom: 1px solid var(--line);
  }
  .volume {
    text-align: right;
  }
  .yours > span {
    position: relative;
    left: clamp(44px, calc(var(--ref) * 100%), calc(100% - 44px));
    display: inline-block;
    transform: translateX(-50%);
    white-space: nowrap;
  }
  .yours b {
    color: var(--muff-ink);
    font-weight: inherit;
  }
  /* A rolagem e o destaque das linhas ficam na margem da página: o conteúdo termina junto com o cartão. */
  .rows {
    min-height: 0;
    margin: 0 calc(-1 * (var(--bleed) + var(--scrollbar))) 0 calc(-1 * var(--bleed));
    padding: 0 var(--bleed) var(--space-6);
    outline: none;
  }
  /* A gaveta empurra as colunas: até ela chegar, o que ainda está à direita continua à vista. */
  :global(:root:active-view-transition-type(open)) .rows {
    --under: 320px;
    margin-right: calc(-1 * (var(--bleed) + var(--scrollbar) + var(--under)));
    padding-right: calc(var(--bleed) + var(--under));
  }
  .tr {
    height: 52px;
    color: var(--ink);
  }
  .tr :global(.st-cover) {
    transition: transform 0.16s var(--ease-settle);
  }
  /* Apertada, a capa se recolhe antes de saltar. */
  .tr:active :global(.st-cover) {
    transform: scale(0.9);
  }
  /* Ao fechar a gaveta, as barras que ela escondia esperam os números passarem. */
  @container page (width < 1000px) {
    :global(:root:active-view-transition-type(close)) :is(.cell-bar, .yours) {
      animation: st-appear 0.18s 0.2s backwards;
    }
  }
  /* E, onde o estado estava embaixo do nome, ele espera também, para não passar por cima dele. */
  @container page (width < 800px) {
    :global(:root:active-view-transition-type(close)) .cell-state {
      animation: st-appear 0.18s 0.2s backwards;
    }
  }
  .cell-bar {
    position: relative;
    align-self: stretch;
    display: grid;
    align-items: center;
  }
  .cell-bar::after {
    content: "";
    position: absolute;
    inset: 0 auto -1px calc(var(--ref) * 100% - 1px);
    width: 2px;
    background: var(--muff-ink);
  }
  .cell-state {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .cell-state :global(.st-sign) {
    width: 22px;
    height: 22px;
  }
  .lines {
    display: grid;
    min-width: 0;
  }
  .doing {
    font: 500 13px/18px var(--font-sans);
    white-space: nowrap;
  }
  .about {
    color: var(--ink-muted);
    font: 400 12px/16px var(--font-sans);
    white-space: nowrap;
  }
  .cell-volume {
    display: grid;
    justify-items: end;
  }
  .level {
    font: 500 15px/18px var(--font-mono);
    font-variant-numeric: tabular-nums;
  }
  /* Menos espaço: o estado fica com o desenho e a frase principal. */
  @container page (width < 780px) {
    .th,
    .tr {
      --columns: minmax(0, 1fr) 182px 22cqw var(--volume);
    }
    .lines .about {
      display: none;
    }
  }
  /* Com o detalhe aberto, a barra já está lá. */
  @container page (width < 680px) {
    .th,
    .tr {
      --columns: minmax(0, 1fr) 182px var(--volume);
    }
    .cell-bar,
    .yours {
      display: none;
    }
  }
  /* Numa janela pequena, o estado desce para baixo do nome. */
  @container page (width < 480px) {
    .th,
    .tr {
      --columns: minmax(0, 1fr) var(--volume);
    }
    .state,
    .cell-state :global(.st-sign) {
      display: none;
    }
    .cell-name,
    .cell-state {
      grid-area: 1 / 1;
      position: relative;
    }
    .cell-name .st-row__name {
      position: relative;
      top: -9px;
    }
    .cell-state {
      top: 9px;
      margin-left: 42px;
    }
    .doing {
      color: var(--ink-muted);
      font: 400 12px/16px var(--font-sans);
    }
  }
  .cell-name {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .none {
    padding: var(--space-6) 0;
  }
</style>
