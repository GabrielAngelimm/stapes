<!--
  Biblioteca: o jogo tocando agora em cima, depois todos os jogos da Steam com o que o
  Stapes sabe de cada um. Uma linha escolhida abre o detalhe ao lado.
-->
<script lang="ts">
  import Icon from "../../lib/components/Icon.svelte";
  import { openGame, type LibraryEntry } from "../../lib/game";
  import { levelOf, liveSound } from "../../lib/levels";
  import {
    FILTERS,
    countByFilter,
    matchesFilter,
    matchesSearch,
    sortLibrary,
    type LibraryFilter,
  } from "../../lib/library";
  import type { GameKey, MeterFrame, Snapshot } from "../../lib/protocol";
  import GameTable from "./GameTable.svelte";
  import NowPlaying from "./NowPlaying.svelte";

  interface Props {
    snapshot: Snapshot;
    games: LibraryEntry[];
    meter: MeterFrame | null;
    selected: GameKey | null;
    /** `cover` é a capa clicada, que voa até o detalhe. */
    onselect: (game: GameKey, cover?: HTMLElement | null) => void;
    /** Vai para a seção em que o jogador escolhe o volume dele. */
    onpickvolume: () => void;
  }
  let { snapshot, games, meter, selected, onselect, onpickvolume }: Props = $props();

  const { referenceLufs, settings, steamGames } = $derived(snapshot);
  const session = $derived(snapshot.sessions[0]);

  let filter = $state<LibraryFilter>("all");
  let query = $state("");
  let search = $state<HTMLInputElement>();
  const counts = $derived(countByFilter(games));
  // O último jogo de um filtro saiu dele: a lista inteira volta, em vez de uma página vazia.
  $effect(() => {
    if (counts[filter] === 0) filter = "all";
  });
  const shown = $derived(sortLibrary(games).filter((game) => matchesFilter(game, filter) && matchesSearch(game, query)));

  /** Ctrl+F busca na biblioteca, como em qualquer lista. */
  function find({ ctrlKey, key }: KeyboardEvent) {
    if (!ctrlKey || key.toLowerCase() !== "f") return;
    search?.focus();
    search?.select();
  }

  const summary = $derived.by(() => {
    const kind = games.every(({ game }) => game.startsWith("steam:")) ? " da Steam" : "";
    const total = `${counts.all} ${counts.all === 1 ? "jogo" : "jogos"}${kind}`;
    if (counts.measured === 0) return `${total}, nenhum medido ainda`;
    return `${total}, ${counts.measured} ${counts.measured === 1 ? "medido" : "medidos"}`;
  });
</script>

<svelte:window onkeydown={find} />

<main class="main">
  <div class="head">
    <div class="st-head">
      <h1 class="title">Biblioteca</h1>
      {#if games.length > 0}<div class="caption muted">{summary}</div>{/if}
    </div>
    {#if games.length > 0}
      <label class="st-field search" data-glide>
        <Icon name="search" />
        <!-- Esc limpa a busca antes de fechar o detalhe. -->
        <input
          type="search"
          placeholder="Buscar jogo"
          aria-label="Buscar jogo"
          bind:value={query}
          bind:this={search}
          onkeydown={(event) => event.key === "Escape" && query && event.stopPropagation()}
        />
      </label>
    {/if}
  </div>

  {#if !settings.referenceChosen}
    <section class="invite">
      <div>
        <h2 class="heading">Escolha o seu volume</h2>
        <p class="caption muted">É o mais alto que um jogo pode tocar. Por enquanto, o Stapes usa {levelOf(referenceLufs)}.</p>
      </div>
      <button class="st-btn st-btn--primary" type="button" onclick={onpickvolume}>Escolher</button>
    </section>
  {/if}

  {#if session}
    <NowPlaying
      game={openGame(session)}
      live={liveSound(session, meter)}
      {referenceLufs}
      onopen={(art) => onselect(session.game, art)}
    />
  {/if}

  {#if games.length > 0}
    <div class="st-seg filters" role="group" aria-label="Filtrar jogos">
      {#each FILTERS as { id, label } (id)}
        {#if id === "all" || counts[id] > 0}
          <button type="button" data-filter={id} aria-pressed={filter === id} onclick={() => (filter = id)}>
            {label}<span class="num">{counts[id]}</span>
          </button>
        {/if}
      {/each}
    </div>
    <GameTable games={shown} {referenceLufs} {selected} {onselect}>
      {query.trim() ? `Nenhum jogo com “${query.trim()}”.` : "Nenhum jogo neste filtro."}
    </GameTable>
  {:else if steamGames === 0}
    <div class="empty">
      <h2 class="heading">Nenhum jogo da Steam encontrado</h2>
      <p class="body muted st-lines">
        <span>Por enquanto, o Stapes só protege jogos da Steam.</span>
        <span>Com ela instalada, os jogos aparecem aqui sozinhos.</span>
      </p>
    </div>
  {:else}
    <p class="body muted">Carregando a biblioteca…</p>
  {/if}
</main>

<style>
  .main {
    /* As colunas da lista. Numa janela larga, o jogo tocando usa as mesmas: a linha do volume é uma só. */
    --name: calc(220px + 10cqw);
    --state: 214px;
    --volume: 64px;
    container: page / inline-size;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: var(--space-6) var(--page) 0;
    gap: var(--space-4);
  }
  .main > :global(*) {
    max-width: var(--page-max);
  }
  .head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--space-4);
    margin-bottom: var(--space-2);
  }
  /* Numa janela pequena, é a busca que cede: o resumo da biblioteca fica numa linha só. */
  .head .caption {
    white-space: nowrap;
  }
  .search {
    flex: 0 1 200px;
    min-width: 120px;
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
  .filters {
    align-self: start;
  }
  /* Com o detalhe aberto numa janela pequena cabem quatro filtros. Sai um dos dois que menos se usam,
     e nunca o que está aberto. */
  @container page (width < 500px) {
    [data-filter="notGames"]:not([aria-pressed="true"]),
    .st-seg:has([data-filter="notGames"][aria-pressed="true"]) [data-filter="ignored"] {
      display: none;
    }
    .st-seg button {
      padding-inline: 8px;
    }
    .st-seg .num {
      margin-left: 4px;
    }
  }

  .empty {
    display: grid;
    gap: var(--space-1);
  }
</style>
