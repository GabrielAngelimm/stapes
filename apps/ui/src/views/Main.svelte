<!--
  A janela principal: barra de título própria, barra lateral com as seções e o estado do
  Stapes, e a seção aberta. Existe só enquanto está aberta: fechar libera a memória.
-->
<script lang="ts">
  import Icon from "../lib/components/Icon.svelte";
  import StatusText from "../lib/components/StatusText.svelte";
  import TitleBar from "../lib/components/TitleBar.svelte";
  import type { EngineLink } from "../lib/engine";
  import { describeState, formatLufs } from "../lib/format";
  import { DEFAULT_BLIND_SHIELD, DEFAULT_REFERENCE } from "../lib/levels";
  import type { GameKey, LibraryGame, MeterFrame, Snapshot } from "../lib/protocol";
  import GameDetail from "./main/GameDetail.svelte";
  import LibraryView from "./main/LibraryView.svelte";
  import SettingsView from "./main/SettingsView.svelte";

  let { engine, onready }: { engine: EngineLink; onready?: () => void } = $props();

  let snapshot = $state<Snapshot | null>(null);
  let games = $state<LibraryGame[]>([]);
  let meter = $state<MeterFrame | null>(null);
  let selected = $state<GameKey | null>(null);
  let section = $state<"library" | "settings">("library");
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

  const status = $derived.by(() => {
    const session = snapshot?.sessions[0];
    if (session) return describeState(session.state);
    return { text: "Em espera", tone: "idle" as const };
  });
</script>

<!-- Esc fecha o detalhe, como qualquer painel lateral. -->
<svelte:window onkeydown={(event) => event.key === "Escape" && (selected = null)} />

<div class="win">
  <TitleBar />
  <div class="body" class:with-detail={section === "library" && selectedGame}>
    <nav class="side" aria-label="Seções">
      <div class="nav">
        <button
          type="button"
          class="item"
          aria-current={section === "library" ? "page" : undefined}
          onclick={() => (section = "library")}
        >
          <Icon name="library" />Biblioteca<span class="n">{games.length || ""}</span>
        </button>
        <button
          type="button"
          class="item"
          aria-current={section === "settings" ? "page" : undefined}
          onclick={() => (section = "settings")}
        >
          <Icon name="sliders" />Ajustes
        </button>
      </div>
      <div class="side-foot">
        <StatusText text={status.text} tone={status.tone} />
        <div class="pair">
          <span class="label">Referência</span>
          <span class="readout-sm">{formatLufs(referenceLufs)}</span>
        </div>
        {#if snapshot}
          <div class="pair">
            <span class="label">Modo</span>
            <span class="caption muted">{snapshot.settings.mode === "levelAll" ? "Nivelar todos" : "Contra susto"}</span>
          </div>
        {/if}
      </div>
    </nav>

    {#if section === "settings" && snapshot}
      <SettingsView
        settings={snapshot.settings}
        referenceLufs={snapshot.referenceLufs}
        {engineVersion}
        send={(message) => engine.send(message)}
      />
    {:else}
      <LibraryView {snapshot} {referenceLufs} {games} {meter} {selected} onselect={(game) => (selected = game)} />
    {/if}
    {#if section === "library" && selectedGame}
      <GameDetail
        game={selectedGame}
        session={selectedSession}
        {referenceLufs}
        blindShieldDb={snapshot?.settings.blindShieldDb ?? DEFAULT_BLIND_SHIELD}
        marginDb={snapshot?.settings.mode === "againstJumpScares" ? snapshot.settings.jumpScareMarginDb : 0}
        send={(message) => engine.send(message)}
        onclose={() => (selected = null)}
      />
    {/if}
  </div>
</div>

<style>
  .win {
    width: 100vw;
    height: 100vh;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    background: var(--ground);
    color: var(--ink);
    overflow: hidden;
  }
  /* Rolagem fina e escura, como o resto da janela, nunca a barra clara padrão. */
  .win :global(*) {
    scrollbar-width: thin;
    scrollbar-color: var(--line-strong) transparent;
  }
  .body {
    display: grid;
    grid-template-columns: 196px minmax(0, 1fr);
    min-height: 0;
  }
  .body.with-detail {
    grid-template-columns: 196px minmax(0, 1fr) 312px;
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
    display: grid;
    gap: 2px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 10px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--ink-muted);
    font: 500 13px/18px var(--font-sans);
    text-align: left;
  }
  .item:hover {
    background: var(--surface-raised);
    color: var(--ink);
  }
  .item[aria-current="page"] {
    background: var(--surface-raised);
    color: var(--ink);
    font-weight: 600;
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
    display: grid;
    gap: var(--space-3);
    padding: var(--space-3) 10px var(--space-1);
    border-top: 1px solid var(--line);
  }
  .pair {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-2);
  }
</style>
