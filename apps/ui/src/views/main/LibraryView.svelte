<!--
  Biblioteca: o jogo tocando agora em cima, depois todos os jogos da Steam com o que o
  Stapes sabe de cada um. Uma linha escolhida abre o detalhe ao lado.
-->
<script lang="ts">
  import Cover from "../../lib/components/Cover.svelte";
  import Icon from "../../lib/components/Icon.svelte";
  import LevelBar from "../../lib/components/LevelBar.svelte";
  import LevelMeter from "../../lib/components/LevelMeter.svelte";
  import MeasureProgress from "../../lib/components/MeasureProgress.svelte";
  import StatusText from "../../lib/components/StatusText.svelte";
  import VolumeReadout from "../../lib/components/VolumeReadout.svelte";
  import { describeSession, formatLevel } from "../../lib/format";
  import { gameImage } from "../../lib/image.svelte";
  import { gameVolume, sessionLevels, toLevel } from "../../lib/levels";
  import {
    FILTERS,
    countByFilter,
    describeLibraryState,
    matchesFilter,
    matchesSearch,
    sortLibrary,
    type LibraryFilter,
  } from "../../lib/library";
  import type { GameKey, LibraryGame, MeterFrame, Snapshot } from "../../lib/protocol";

  interface Props {
    snapshot: Snapshot | null;
    referenceLufs: number;
    games: LibraryGame[];
    meter: MeterFrame | null;
    selected: GameKey | null;
    onselect: (game: GameKey) => void;
    /** Vai para a seção em que o jogador escolhe o volume dele. */
    onpickvolume: () => void;
  }
  let { snapshot, referenceLufs, games, meter, selected, onselect, onpickvolume }: Props = $props();

  let filter = $state<LibraryFilter>("all");
  let query = $state("");
  let list = $state<HTMLElement | null>(null);

  const sessions = $derived(new Map((snapshot?.sessions ?? []).map((s) => [s.game, s] as const)));
  const now = $derived(snapshot?.sessions[0] ?? null);
  const nowVolume = $derived(now && gameVolume(now));
  const nowBanner = gameImage(() => now?.art.banner ?? null);

  const counts = $derived(countByFilter(games));
  const sorted = $derived(sortLibrary(games, new Set(sessions.keys())));
  const visible = $derived(sorted.filter((g) => matchesFilter(g, filter) && matchesSearch(g, query)));
  const allSteam = $derived(games.every((g) => g.game.startsWith("steam:")));

  const summary = $derived.by(() => {
    const total = `${counts.all} ${counts.all === 1 ? "jogo" : "jogos"}${allSteam ? " da Steam" : ""}`;
    if (counts.measured === 0) return `${total}, nenhum medido ainda`;
    return `${total}, ${counts.measured} ${counts.measured === 1 ? "medido" : "medidos"}`;
  });

  /** Setas para cima e para baixo andam pela lista, como em qualquer lista do Windows. */
  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp" && event.key !== "Home" && event.key !== "End") return;
    event.preventDefault();
    const index = visible.findIndex((g) => g.game === selected);
    const next =
      event.key === "Home"
        ? 0
        : event.key === "End"
          ? visible.length - 1
          : Math.min(visible.length - 1, Math.max(0, index + (event.key === "ArrowDown" ? 1 : -1)));
    const game = visible[next];
    if (!game) return;
    onselect(game.game);
    list?.querySelector<HTMLElement>(`[data-game="${CSS.escape(game.game)}"]`)?.focus();
  }
</script>

<main class="main st-rise">
  <div class="head">
    <div class="st-head">
      <h1 class="title">Biblioteca</h1>
      {#if games.length > 0}
        <div class="caption muted">{summary}</div>
      {/if}
    </div>
    {#if games.length > 0}
      <label class="st-field search">
        <Icon name="search" />
        <input type="search" placeholder="Buscar jogo" aria-label="Buscar jogo" bind:value={query} />
      </label>
    {/if}
  </div>

  {#if snapshot && !snapshot.settings.referenceChosen}
    <section class="invite">
      <div>
        <h2 class="heading">Escolha o seu volume</h2>
        <p class="caption muted">É o mais alto que um jogo pode tocar. Por enquanto, o Stapes usa {formatLevel(referenceLufs)}.</p>
      </div>
      <button class="st-btn st-btn--primary" type="button" onclick={onpickvolume}>Escolher</button>
    </section>
  {/if}

  {#if now}
    <section class="now" aria-label={`Tocando agora: ${now.title}`}>
      {#if nowBanner.url}
        <img class="now-art" src={nowBanner.url} alt="" decoding="async" onerror={nowBanner.fail} />
      {/if}
      <div class="now-cover" class:alone={!nowBanner.url}>
        <Cover game={now.game} title={now.title} art={now.art} large />
      </div>
      <div class="now-body">
        <div class="now-top">
          <div class="who">
            <span class="heading name">{now.title}</span>
            <span class="caption muted">{describeSession(now, referenceLufs)}</span>
          </div>
          {#if nowVolume}<VolumeReadout volume={nowVolume} large />{/if}
        </div>
        <LevelMeter {...sessionLevels(now, meter)} {referenceLufs} large labelled />
        {#if now.state.kind === "measuring"}
          <MeasureProgress {...now.state} />
        {/if}
      </div>
    </section>
  {/if}

  {#if games.length === 0}
    <div class="empty">
      {#if snapshot && snapshot.steamGames === 0}
        <h2 class="heading">Nenhum jogo da Steam encontrado</h2>
        <p class="body">Por enquanto, o Stapes protege os jogos instalados pela Steam. Quando a Steam estiver neste PC, os jogos aparecem aqui sozinhos.</p>
      {:else}
        <p class="body muted">Carregando a biblioteca…</p>
      {/if}
    </div>
  {:else}
    <div class="tools">
      <div class="st-seg" role="group" aria-label="Filtrar jogos">
        {#each FILTERS as option (option.id)}
          {#if option.id === "all" || counts[option.id] > 0 || filter === option.id}
            <button type="button" aria-pressed={filter === option.id} onclick={() => (filter = option.id)}>
              {option.label}<span class="num">{counts[option.id]}</span>
            </button>
          {/if}
        {/each}
      </div>
    </div>

    <div class="table">
      <div class="th label" aria-hidden="true">
        <span>Jogo</span><span class="state">Estado</span><span class="volume">Volume</span>
      </div>
      <div class="rows st-scroll" role="listbox" aria-label="Jogos" tabindex="-1" bind:this={list} {onkeydown}>
        {#each visible as game (game.game)}
          {@const session = sessions.get(game.game)}
          {@const state = describeLibraryState(game, session, referenceLufs)}
          {@const volume = gameVolume(session ?? game)}
          {@const current = game.game === selected}
          <div
            class="tr"
            role="option"
            aria-selected={current}
            tabindex={current || (selected === null && game === visible[0]) ? 0 : -1}
            data-game={game.game}
            onclick={() => onselect(game.game)}
            onkeydown={(event) => (event.key === "Enter" || event.key === " ") && (event.preventDefault(), onselect(game.game))}
          >
            <span class="cell-name">
              <Cover game={game.game} title={game.title} art={game.art} />
              <span class="st-row__name">{game.title}</span>
            </span>
            <span class="cell-state state">
              {#if state.bars}
                <StatusText text={state.text} tone={state.tone} />
              {:else}
                {state.text}
              {/if}
            </span>
            <span class="cell-bar">{#if volume}<LevelBar {volume} yourLevel={toLevel(referenceLufs)} />{/if}</span>
            <VolumeReadout {volume} />
          </div>
        {:else}
          <p class="none body muted">
            {query.trim() ? `Nenhum jogo com “${query.trim()}”.` : "Nenhum jogo neste filtro."}
          </p>
        {/each}
      </div>
    </div>
  {/if}
</main>

<style>
  .main {
    container: page / inline-size;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: var(--space-6) var(--page) 0;
    gap: var(--space-4);
  }
  .head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--space-4);
  }
  .search {
    width: 200px;
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--ink);
    font: 400 12px/16px var(--font-sans);
    padding: 0;
    outline: none;
  }
  .search input::placeholder {
    color: var(--ink-muted);
  }
  .search input::-webkit-search-cancel-button {
    filter: grayscale(1);
  }

  .invite {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    padding: var(--space-4);
    background: var(--surface-raised);
    border-radius: var(--radius-md);
  }
  .now {
    --behind: var(--surface-raised);
    flex: none;
    display: flex;
    background: var(--surface-raised);
    border-radius: var(--radius-md);
    overflow: hidden;
  }
  .now-art {
    flex: none;
    width: 272px;
    min-height: 127px;
    object-fit: cover;
  }
  .now-cover {
    display: none;
    padding: var(--space-4) 0 var(--space-4) var(--space-4);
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
  .name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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
      justify-content: start;
      gap: 6px;
    }
  }

  .tools {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .table {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-height: 0;
    flex: 1;
  }
  .th,
  .tr {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 132px 24cqw 68px;
    gap: var(--space-4);
    align-items: center;
    padding: 0 10px;
  }
  .th {
    height: 28px;
    border-bottom: 1px solid var(--line);
  }
  .volume {
    grid-column: span 2;
  }
  /* A rolagem fica na margem da página: as linhas terminam junto com o cabeçalho e o cartão. */
  .rows {
    min-height: 0;
    margin-right: calc(-1 * var(--scrollbar));
    padding-bottom: var(--space-6);
    outline: none;
  }
  .tr {
    height: 44px;
    border-bottom: 1px solid var(--line);
    font-size: 12px;
    color: var(--ink);
    cursor: pointer;
  }
  .tr:hover {
    background: var(--surface);
  }
  .tr[aria-selected="true"] {
    background: var(--muff-wash);
    border-bottom-color: transparent;
    border-radius: var(--radius-sm);
  }
  .tr:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
    border-radius: var(--radius-sm);
  }
  .cell-state {
    display: flex;
    align-items: center;
    min-width: 0;
    color: var(--ink-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Com o detalhe aberto, a barra já está lá. Numa janela pequena, o nome vale mais que o estado. */
  @container page (width < 680px) {
    .th,
    .tr {
      grid-template-columns: minmax(0, 1fr) 132px 68px;
    }
    .cell-bar {
      display: none;
    }
    .volume {
      grid-column: auto;
      text-align: right;
    }
  }
  @container page (width < 480px) {
    .th,
    .tr {
      grid-template-columns: minmax(0, 1fr) 68px;
    }
    .state {
      display: none;
    }
  }
  .cell-name {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .none {
    padding: var(--space-6) 10px;
  }

  .empty {
    display: grid;
    gap: var(--space-1);
    max-width: 420px;
  }
  .empty p {
    color: var(--ink-muted);
  }
</style>
