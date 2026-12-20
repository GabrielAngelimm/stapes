<!--
  A janela principal: barra de título própria, barra lateral com as seções e o estado do
  Stapes, e a seção aberta. Existe só enquanto está aberta: fechar libera a memória.
-->
<script lang="ts">
  import Icon from "../lib/components/Icon.svelte";
  import StatusText from "../lib/components/StatusText.svelte";
  import TitleBar from "../lib/components/TitleBar.svelte";
  import type { EngineLink } from "../lib/engine";
  import { describeState, formatLevel } from "../lib/format";
  import { DEFAULT_REFERENCE } from "../lib/levels";
  import { countByFilter } from "../lib/library";
  import { moveTo } from "../lib/motion";
  import type { GameKey, LibraryGame, MeterFrame, Snapshot } from "../lib/protocol";
  import GameDetail, { type Arrival } from "./main/GameDetail.svelte";
  import LibraryView from "./main/LibraryView.svelte";
  import SettingsView from "./main/SettingsView.svelte";
  import VolumeView from "./main/VolumeView.svelte";

  let { engine, onready }: { engine: EngineLink; onready?: () => void } = $props();

  let snapshot = $state<Snapshot | null>(null);
  let games = $state<LibraryGame[]>([]);
  let meter = $state<MeterFrame | null>(null);
  let selected = $state<GameKey | null>(null);
  const SECTIONS = ["library", "volume", "settings"] as const;
  type Section = (typeof SECTIONS)[number];
  let section = $state<Section>("library");
  let engineVersion = $state<string | null>(null);

  $effect(() => {
    const disconnect = engine.connect({
      snapshot: (next) => (snapshot = next),
      hello: (version) => (engineVersion = version),
      meter: (frame) => (meter = frame),
      library: (library) => {
        games = library.games;
        onready?.();
      },
    });
    engine.watch("library", true);
    engine.watch("meters", true);
    return disconnect;
  });

  const referenceLufs = $derived(snapshot?.referenceLufs ?? DEFAULT_REFERENCE);
  const selectedGame = $derived(games.find((g) => g.game === selected) ?? null);
  const selectedSession = $derived(snapshot?.sessions.find((s) => s.game === selected));

  let body = $state<HTMLElement | null>(null);
  /** Como o jogo aberto chegou ao detalhe: junto com a gaveta, no lugar de outro, ou na hora. */
  let arrival = $state<Arrival>("still");

  /** A capa de um jogo na lista aberta, se ela está à vista. */
  function coverOf(game: GameKey): HTMLElement | null {
    const cover = body?.querySelector<HTMLElement>(`[data-game="${CSS.escape(game)}"] .st-cover`);
    const list = cover?.closest(".st-scroll")?.getBoundingClientRect();
    if (!cover || !list) return null;
    const { top, height } = cover.getBoundingClientRect();
    const middle = top + height / 2;
    return middle > list.top && middle < list.bottom ? cover : null;
  }
  /** A arte do jogo aberto no detalhe, e não a do anterior, que ainda está sumindo. */
  const heroArt = () => body?.querySelector<HTMLElement>("aside .art img:not([inert]), aside .who .st-cover") ?? null;

  /** Troca de seção: a página vem do lado do menu para onde o jogador foi. */
  function go(next: Section) {
    if (next === section) return;
    const change = SECTIONS.indexOf(next) > SECTIONS.indexOf(section) ? "down" : "up";
    moveTo([change], () => (section = next));
  }
  /**
   * Abre o detalhe: a gaveta entra pela direita, e a capa clicada voa até ela. Com a gaveta já
   * aberta, nada voa: só ela muda, de um jogo para o outro. Sem capa (as setas do teclado), na hora.
   */
  function open(game: GameKey, cover: HTMLElement | null = null) {
    const isOpen = section === "library" && selectedGame !== null;
    if (isOpen && game === selected) return;
    const show = () => {
      arrival = !isOpen ? "drawer" : cover ? "swap" : "still";
      section = "library";
      selected = game;
    };
    if (!isOpen) moveTo(section === "library" ? ["open"] : ["up", "open"], show, { from: cover, to: heroArt });
    else if (cover) moveTo(["swap"], show, { to: heroArt });
    else show();
  }
  /** Fecha o detalhe: a gaveta volta pela direita, e a arte volta a ser a capa na lista. */
  function close() {
    const game = selected;
    if (section !== "library" || game === null) return;
    const art = coverOf(game) && heroArt();
    moveTo(["close"], () => (selected = null), art ? { from: art, to: () => coverOf(game) } : undefined);
  }

  /**
   * Algo que não é jogo sai da biblioteca, e a gaveta dele fecha junto. A lista muda no clique, dentro
   * da mesma animação: a que o motor manda em seguida só confirma.
   */
  function setIsGame(game: GameKey, isGame: boolean) {
    moveTo([isGame ? "swap" : "close"], () => {
      games = games.map((each) => (each.game === game ? { ...each, isGame } : each));
      if (!isGame) selected = null;
      engine.send({ type: isGame ? "isAGame" : "notAGame", game });
    });
  }

  const status = $derived.by(() => {
    const session = snapshot?.sessions[0];
    if (session) return describeState(session.state);
    return { text: "Em espera", tone: "idle" as const };
  });
</script>

<!-- Esc fecha o detalhe, como qualquer painel lateral. -->
<svelte:window onkeydown={(event) => event.key === "Escape" && close()} />

<div class="win">
  <TitleBar />
  <div class="body st-fade" class:with-detail={section === "library" && selectedGame} bind:this={body}>
    <nav class="side" aria-label="Seções">
      <div class="nav" style:--at={SECTIONS.indexOf(section)}>
        <!-- O destaque da seção aberta desliza até a próxima. -->
        <span class="pill" aria-hidden="true"></span>
        <button
          type="button"
          class="item"
          aria-current={section === "library" ? "page" : undefined}
          onclick={() => go("library")}
        >
          <Icon name="library" />Biblioteca<span class="n">{countByFilter(games).all || ""}</span>
        </button>
        <button
          type="button"
          class="item"
          aria-current={section === "volume" ? "page" : undefined}
          onclick={() => go("volume")}
        >
          <Icon name="headphones" />Seu volume<span class="n">{formatLevel(referenceLufs)}</span>
        </button>
        <button
          type="button"
          class="item"
          aria-current={section === "settings" ? "page" : undefined}
          onclick={() => go("settings")}
        >
          <Icon name="sliders" />Ajustes
        </button>
      </div>
      <div class="side-foot">
        <StatusText text={status.text} tone={status.tone} />
      </div>
    </nav>

    {#if section === "settings" && snapshot}
      <SettingsView
        settings={snapshot.settings}
        referenceLufs={snapshot.referenceLufs}
        {engineVersion}
        send={(message) => engine.send(message)}
      />
    {:else if section === "volume" && snapshot}
      <VolumeView
        {games}
        referenceLufs={snapshot.referenceLufs}
        chosen={snapshot.settings.referenceChosen}
        send={(message) => engine.send(message)}
        onopen={(game) => open(game)}
      />
    {:else}
      <LibraryView
        {snapshot}
        {referenceLufs}
        {games}
        {meter}
        {selected}
        onselect={open}
        onpickvolume={() => go("volume")}
      />
    {/if}
    {#if section === "library" && selectedGame}
      <GameDetail
        game={selectedGame}
        session={selectedSession}
        {referenceLufs}
        {arrival}
        send={(message) => engine.send(message)}
        onisgame={(isGame) => setIsGame(selectedGame.game, isGame)}
        onclose={close}
      />
    {/if}
  </div>
</div>

<style>
  .win {
    /* A margem das seções: a mesma em todas, para o título não pular ao trocar. */
    --page: clamp(var(--space-6), 3vw, var(--space-8));
    width: 100vw;
    height: 100vh;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    background: var(--ground);
    color: var(--ink);
    overflow: hidden;
  }
  .body {
    display: grid;
    grid-template-columns: 196px minmax(0, 1fr);
    min-height: 0;
  }
  .body.with-detail {
    grid-template-columns: 196px minmax(0, 1fr) 320px;
  }

  .side {
    display: flex;
    flex-direction: column;
    padding: var(--space-3) var(--space-2);
    background: var(--surface);
    border-right: 1px solid var(--line);
    min-height: 0;
  }
  .nav {
    --step: 36px;
    position: relative;
    display: grid;
    gap: calc(var(--step) - 34px);
  }
  .pill {
    position: absolute;
    inset: 0 0 auto;
    height: 34px;
    border-radius: var(--radius-sm);
    background: var(--surface-raised);
    transform: translateY(calc(var(--at) * var(--step)));
    transition: transform 0.34s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--ink-muted);
    /* O mesmo peso aberto ou não: em negrito, o nome mudaria de largura ao ser escolhido. */
    font: 550 13px/18px var(--font-sans);
    text-align: left;
    transition:
      background-color 0.14s,
      color 0.14s;
  }
  .item:hover {
    background: var(--surface-raised);
    color: var(--ink);
  }
  .item[aria-current="page"] {
    background: transparent;
    color: var(--ink);
  }
  .item:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  .n {
    margin-left: auto;
    font: 500 11px var(--font-mono);
    color: var(--ink-muted);
  }
  .side-foot {
    margin-top: auto;
    padding: var(--space-3) 10px var(--space-1);
    border-top: 1px solid var(--line);
  }
</style>
