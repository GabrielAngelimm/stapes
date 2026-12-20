<!--
  Biblioteca: o jogo tocando agora em cima, depois todos os jogos da Steam com o que o
  Stapes sabe de cada um. Uma linha escolhida abre o detalhe ao lado.
-->
<script lang="ts">
  import { flip } from "svelte/animate";
  import { cubicOut } from "svelte/easing";

  import Cover from "../../lib/components/Cover.svelte";
  import Icon from "../../lib/components/Icon.svelte";
  import LevelBar from "../../lib/components/LevelBar.svelte";
  import LevelMeter from "../../lib/components/LevelMeter.svelte";
  import MeasureProgress from "../../lib/components/MeasureProgress.svelte";
  import StateSign from "../../lib/components/StateSign.svelte";
  import VolumeReadout from "../../lib/components/VolumeReadout.svelte";
  import { describeChange, describeSession, formatLevel } from "../../lib/format";
  import { gameImage, openAhead, reveal } from "../../lib/image.svelte";
  import { LEVEL_MAX, gameVolume, sessionLevels, toLevel } from "../../lib/levels";
  import {
    FILTERS,
    countByFilter,
    describeLibraryState,
    matchesFilter,
    matchesSearch,
    sortLibrary,
    type LibraryFilter,
  } from "../../lib/library";
  import { fade, stillScreen } from "../../lib/motion";
  import type { GameKey, LibraryGame, MeterFrame, Snapshot } from "../../lib/protocol";

  interface Props {
    snapshot: Snapshot | null;
    referenceLufs: number;
    games: LibraryGame[];
    meter: MeterFrame | null;
    selected: GameKey | null;
    /** `cover` é a capa clicada, que voa até o detalhe. */
    onselect: (game: GameKey, cover?: HTMLElement | null) => void;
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
  // O último jogo de um filtro saiu dele: a lista inteira volta, em vez de uma página vazia.
  $effect(() => {
    if (counts[filter] === 0) filter = "all";
  });
  const sorted = $derived(sortLibrary(games, new Set(sessions.keys())));
  const visible = $derived(sorted.filter((g) => matchesFilter(g, filter) && matchesSearch(g, query)));
  const allSteam = $derived(games.every((g) => g.game.startsWith("steam:")));

  const summary = $derived.by(() => {
    const total = `${counts.all} ${counts.all === 1 ? "jogo" : "jogos"}${allSteam ? " da Steam" : ""}`;
    if (counts.measured === 0) return `${total}, nenhum medido ainda`;
    return `${total}, ${counts.measured} ${counts.measured === 1 ? "medido" : "medidos"}`;
  });

  /** A arte do jogo tocando, na forma que cabe na página agora. */
  let nowCard = $state<HTMLElement | null>(null);
  const nowArt = () =>
    [...(nowCard?.querySelectorAll<HTMLElement>(".now-art, .st-cover") ?? [])].find((art) => art.offsetWidth > 0) ?? null;
  const coverIn = (row: HTMLElement) => row.querySelector<HTMLElement>(".st-cover");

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
    <div class="st-head">
      <h1 class="title">Biblioteca</h1>
      {#if games.length > 0}
        <div class="caption muted">{summary}</div>
      {/if}
    </div>
    {#if games.length > 0}
      <label class="st-field search" data-glide>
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
    <section
      class="now"
      aria-label={`Tocando agora: ${now.title}`}
      onpointerenter={() => openAhead(now.art.banner)}
      bind:this={nowCard}
    >
      {#if nowBanner.url}
        {#key nowBanner.url}
          <img class="now-art st-reveal" src={nowBanner.url} alt="" decoding="async" use:reveal onerror={nowBanner.fail} />
        {/key}
      {/if}
      <div class="now-cover" class:alone={!nowBanner.url}>
        <Cover game={now.game} title={now.title} art={now.art} large />
      </div>
      <div class="now-body" data-glide>
        <div class="now-top">
          <div class="who">
            <!-- O cartão inteiro abre o detalhe: a área do botão cobre ele todo. -->
            <button class="heading name" type="button" onclick={() => onselect(now.game, nowArt())}>{now.title}</button>
            <span class="caption muted">{describeSession(now, referenceLufs)}</span>
          </div>
          <!-- A medição ocupa o lugar do número que ela vai dar: o cartão nunca muda de altura. -->
          <div class="st-figure" class:measuring={now.state.kind === "measuring"}>
            {#if now.state.kind === "measuring"}<MeasureProgress {...now.state} />{:else}<VolumeReadout volume={nowVolume} large />{/if}
          </div>
        </div>
        <LevelMeter {...sessionLevels(now, meter)} {referenceLufs} large labelled />
      </div>
    </section>
  {/if}

  {#if games.length === 0}
    <div class="empty">
      {#if snapshot && snapshot.steamGames === 0}
        <h2 class="heading">Nenhum jogo da Steam encontrado</h2>
        <p class="body st-lines">
          <span>Por enquanto, o Stapes só protege jogos da Steam.</span>
          <span>Com ela instalada, os jogos aparecem aqui sozinhos.</span>
        </p>
      {:else}
        <p class="body muted">Carregando a biblioteca…</p>
      {/if}
    </div>
  {:else}
    <div class="tools">
      <div class="st-seg" role="group" aria-label="Filtrar jogos">
        {#each FILTERS as option (option.id)}
          {#if option.id === "all" || counts[option.id] > 0}
            <button type="button" data-filter={option.id} aria-pressed={filter === option.id} onclick={() => (filter = option.id)}>
              {option.label}<span class="num">{counts[option.id]}</span>
            </button>
          {/if}
        {/each}
      </div>
    </div>

    <!-- O volume do jogador é uma linha só, do nome dela no cabeçalho até o último jogo. -->
    <div class="table" style:--ref={toLevel(referenceLufs) / LEVEL_MAX}>
      <div class="th label" aria-hidden="true">
        <span>Jogo</span>
        <span class="state" data-glide>Estado</span>
        <span class="yours"><span>Seu volume <b>{formatLevel(referenceLufs)}</b></span></span>
        <span class="volume" data-glide>Volume</span>
      </div>
      <div class="rows st-scroll" role="listbox" aria-label="Jogos" tabindex="-1" bind:this={list} {onkeydown}>
        {#each visible as game (game.game)}
          {@const session = sessions.get(game.game)}
          {@const state = describeLibraryState(game, session, referenceLufs)}
          {@const volume = game.isGame ? gameVolume(session ?? game) : null}
          {@const current = game.game === selected}
          <!-- Filtrar, buscar ou abrir um jogo: as linhas andam até o lugar novo. -->
          <div
            class="tr st-hit"
            animate:flip={{ duration: stillScreen() ? 0 : 280, easing: cubicOut }}
            in:fade
            role="option"
            aria-selected={current}
            tabindex={current || (selected === null && game === visible[0]) ? 0 : -1}
            data-game={game.game}
            onpointerenter={() => openAhead(game.art.banner)}
            onclick={(event) => onselect(game.game, coverIn(event.currentTarget))}
            onkeydown={(event) => {
              if (event.key !== "Enter" && event.key !== " ") return;
              event.preventDefault();
              onselect(game.game, coverIn(event.currentTarget));
            }}
          >
            <span class="cell-name">
              <Cover game={game.game} title={game.title} art={game.art} />
              <span class="st-row__name">{game.title}</span>
            </span>
            <span class="cell-state" data-glide>
              <StateSign sign={state.sign} />
              <span class="lines">
                <span class="doing">{state.text}</span>
                <span class="about">{state.about}</span>
              </span>
            </span>
            <span class="cell-bar"><LevelBar {volume} /></span>
            <span class="cell-volume" data-glide>
              {#if volume}
                <span class="level" class:gain={volume.lowered}>{volume.playing}</span>
                <span class="about">{describeChange(volume)}</span>
              {:else}
                <span class="about" aria-label="Ainda sem medição">—</span>
              {/if}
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
  .now {
    --behind: var(--surface-raised);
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
    width: 272px;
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
  /* Cada coluna tem o tamanho do que diz: o nome do jogo fica com o resto. */
  .th,
  .tr {
    --columns: minmax(0, 1fr) 214px 27cqw 64px;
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
    transition: transform 0.16s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  /* Apertada, a capa se recolhe antes de saltar. */
  .tr:active :global(.st-cover) {
    transform: scale(0.9);
  }
  /* Ao fechar a gaveta, as barras esperam os números passarem. */
  :global(:root:active-view-transition-type(close)) :is(.cell-bar, .yours) {
    animation: st-appear 0.18s 0.2s backwards;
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
      --columns: minmax(0, 1fr) 182px 22cqw 64px;
    }
    .lines .about {
      display: none;
    }
  }
  /* Com o detalhe aberto, a barra já está lá. */
  @container page (width < 680px) {
    .th,
    .tr {
      --columns: minmax(0, 1fr) 182px 64px;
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
      --columns: minmax(0, 1fr) 64px;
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

  .empty {
    display: grid;
    gap: var(--space-1);
  }
  .empty p {
    color: var(--ink-muted);
  }
</style>
