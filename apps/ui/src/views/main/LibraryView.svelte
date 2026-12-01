<!--
  Biblioteca: o jogo tocando agora em cima, depois todos os jogos da Steam com o que o
  Stapes sabe de cada um. Uma linha escolhida abre o detalhe ao lado.
-->
<script lang="ts">
  import Cover from "../../lib/components/Cover.svelte";
  import Icon from "../../lib/components/Icon.svelte";
  import LevelMeter from "../../lib/components/LevelMeter.svelte";
  import StatusText from "../../lib/components/StatusText.svelte";
  import { describeSource, describeState, formatGain, formatLufsValue } from "../../lib/format";
  import {
    FILTERS,
    countByFilter,
    describeLibraryState,
    matchesFilter,
    matchesSearch,
    sortLibrary,
    type LibraryFilter,
  } from "../../lib/library";
  import type { GameKey, LibraryGame, MeterFrame, SessionView, Snapshot } from "../../lib/protocol";

  interface Props {
    snapshot: Snapshot | null;
    games: LibraryGame[];
    meter: MeterFrame | null;
    selected: GameKey | null;
    onselect: (game: GameKey) => void;
  }
  let { snapshot, games, meter, selected, onselect }: Props = $props();

  let filter = $state<LibraryFilter>("all");
  let query = $state("");
  let list = $state<HTMLElement | null>(null);

  const referenceLufs = $derived(snapshot?.referenceLufs ?? -21);
  const sessions = $derived(new Map((snapshot?.sessions ?? []).map((s) => [s.game, s] as const)));
  const now = $derived(snapshot?.sessions[0] ?? null);
  const nowGame = $derived(now ? games.find((g) => g.game === now.game) : undefined);
  const liveMeter = $derived(meter && now && meter.session === now.id ? meter : null);

  const counts = $derived(countByFilter(games));
  const sorted = $derived(sortLibrary(games, new Set(sessions.keys())));
  const visible = $derived(sorted.filter((g) => matchesFilter(g, filter) && matchesSearch(g, query)));
  const allSteam = $derived(games.every((g) => g.game.startsWith("steam:")));

  const summary = $derived.by(() => {
    const total = `${counts.all} ${counts.all === 1 ? "jogo" : "jogos"}${allSteam ? " da Steam" : ""}`;
    if (counts.measured === 0) return `${total} · nenhum medido ainda`;
    return `${total} · ${counts.measured} já ${counts.measured === 1 ? "medido" : "medidos"}`;
  });

  const gainOf = (game: LibraryGame, session: SessionView | undefined) => session?.gainDb ?? game.gainDb;
  const isCut = (db: number | null) => db !== null && Math.round(db * 10) < 0;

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

<main class="main">
  <div class="head">
    <div>
      <h1 class="title">Biblioteca</h1>
      <div class="caption muted">{summary}</div>
    </div>
    {#if games.length > 0}
      <label class="st-field search">
        <Icon name="search" />
        <input type="search" placeholder="Buscar jogo" aria-label="Buscar jogo" bind:value={query} />
      </label>
    {/if}
  </div>

  {#if now}
    {@const status = describeState(now.state)}
    {@const cut = Math.round(now.gainDb * 10) < 0}
    <section class="now" aria-label={`Tocando agora: ${now.title}`}>
      <div class="now-top">
        <Cover game={now.game} title={now.title} src={nowGame?.cover ?? null} large />
        <div class="who">
          <span class="heading name">{now.title}</span>
          <span class="caption muted">Tocando agora · {describeSource(now.source)}</span>
        </div>
        <div class="gainbox">
          <span class="readout" class:gain={cut} class:muted={!cut}>{formatGain(now.gainDb)}</span>
          <span class="caption muted">
            {status.tone === "wait" ? "escudo enquanto mede" : cut ? "cortados do jogo" : "sem corte"}
          </span>
        </div>
      </div>
      <LevelMeter
        inputLufs={liveMeter?.inputLufs ?? now.loudnessLufs ?? -40}
        outputLufs={liveMeter?.outputLufs ?? (now.loudnessLufs ?? -40) + now.gainDb}
        {referenceLufs}
        large
        showScale
      />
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
        <span>Jogo</span><span>Estado</span><span class="r measured">Medido</span><span class="r">Ganho</span>
      </div>
      <div class="rows" role="listbox" aria-label="Jogos" tabindex="-1" bind:this={list} {onkeydown}>
        {#each visible as game (game.game)}
          {@const session = sessions.get(game.game)}
          {@const state = describeLibraryState(game, session, referenceLufs)}
          {@const gain = gainOf(game, session)}
          {@const current = game.game === selected}
          <div
            class="tr"
            class:dim={game.ignored}
            role="option"
            aria-selected={current}
            tabindex={current || (selected === null && game === visible[0]) ? 0 : -1}
            data-game={game.game}
            onclick={() => onselect(game.game)}
            onkeydown={(event) => (event.key === "Enter" || event.key === " ") && (event.preventDefault(), onselect(game.game))}
          >
            <span class="cell-name">
              <Cover game={game.game} title={game.title} src={game.cover} />
              <span class="st-row__name">{game.title}</span>
            </span>
            <span class="cell-state">
              {#if state.bars}
                <StatusText text={state.text} tone={state.tone} />
              {:else}
                {state.text}
              {/if}
            </span>
            <span class="readout-sm r muted measured">{game.loudnessLufs === null ? "—" : formatLufsValue(game.loudnessLufs)}</span>
            <span class="st-row__gain" class:gain={isCut(gain)} class:muted={!isCut(gain)}>
              {gain === null ? "—" : formatGain(gain)}
            </span>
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
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: var(--space-6) var(--space-6) 0;
    gap: var(--space-4);
  }
  .head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--space-4);
  }
  h1 {
    margin: 0;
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

  .now {
    display: grid;
    gap: var(--space-3);
    padding: var(--space-4);
    background: var(--surface-raised);
    border-radius: var(--radius-md);
  }
  .now-top {
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) auto;
    gap: var(--space-3);
    align-items: center;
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
  .gainbox {
    display: grid;
    justify-items: end;
    gap: 2px;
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
    container-type: inline-size;
  }
  .th,
  .tr {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(112px, 168px) 64px 76px;
    gap: var(--space-3);
    align-items: center;
    padding: 0 10px;
  }
  .th {
    height: 28px;
    border-bottom: 1px solid var(--line);
  }
  .r {
    text-align: right;
  }
  .rows {
    overflow-y: auto;
    min-height: 0;
    padding-bottom: var(--space-6);
    outline: none;
  }
  .tr {
    height: 44px;
    border-bottom: 1px solid var(--line);
    font-size: 12px;
    color: var(--ink);
    cursor: default;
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
  /* Com o detalhe aberto numa tela pequena, o nome do jogo vale mais que a coluna "Medido",
     que o detalhe já mostra. */
  @container (width < 560px) {
    .th,
    .tr {
      grid-template-columns: minmax(0, 1fr) minmax(96px, 148px) 76px;
    }
    .measured {
      display: none;
    }
  }
  .cell-name {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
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
  .dim {
    opacity: 0.62;
  }
  .none {
    margin: 0;
    padding: var(--space-6) 10px;
  }

  .empty {
    flex: 1;
    display: grid;
    align-content: center;
    gap: var(--space-2);
    max-width: 420px;
    padding-bottom: 64px;
  }
  .empty h2,
  .empty p {
    margin: 0;
  }
  .empty p {
    color: var(--ink-muted);
  }
</style>
