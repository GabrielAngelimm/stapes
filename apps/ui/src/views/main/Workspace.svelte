<!--
  As seções da janela principal: a biblioteca, o volume do jogador e os ajustes, com o menu e o estado do
  Stapes ao lado. O detalhe de um jogo é uma gaveta à direita da biblioteca.
-->
<script lang="ts">
  import { tick } from "svelte";

  import type { Action } from "../../lib/actions";
  import Icon from "../../lib/components/Icon.svelte";
  import StatusText from "../../lib/components/StatusText.svelte";
  import { describeStatus } from "../../lib/format";
  import { closedGame, withSessions } from "../../lib/game";
  import { levelOf, liveSound } from "../../lib/levels";
  import { countByFilter } from "../../lib/library";
  import { moveTo } from "../../lib/motion";
  import type { Place } from "../../lib/native";
  import type { GameKey, LibraryGame, MeterFrame, Snapshot, ToEngine } from "../../lib/protocol";
  import GameDetail, { type Arrival } from "./GameDetail.svelte";
  import LibraryView from "./LibraryView.svelte";
  import SettingsView from "./SettingsView.svelte";
  import VolumeView from "./VolumeView.svelte";

  interface Props {
    snapshot: Snapshot;
    games: LibraryGame[];
    meter: MeterFrame | null;
    version: string | null;
    send: (message: ToEngine) => void;
    /** Ver a apresentação de novo. */
    onpresent: () => void;
  }
  let { snapshot, games, meter, version, send, onpresent }: Props = $props();

  const SECTIONS = [
    { id: "library", name: "Biblioteca", icon: "library" },
    { id: "volume", name: "Seu volume", icon: "headphones" },
    { id: "settings", name: "Ajustes", icon: "sliders" },
  ] as const;
  type Section = (typeof SECTIONS)[number]["id"];
  const placeOf = (section: Section) => SECTIONS.findIndex(({ id }) => id === section);

  let section = $state<Section>("library");
  let selected = $state<GameKey | null>(null);

  const { referenceLufs, sessions, settings } = $derived(snapshot);
  const closed = $derived(games.map(closedGame));
  const library = $derived(withSessions(closed, sessions));
  /** O jogo na gaveta. */
  const detail = $derived(section === "library" ? library.find(({ game }) => game === selected) : undefined);
  const detailSession = $derived(sessions.find(({ game }) => game === selected));
  /** O número ao lado de cada seção. */
  const beside = $derived<Record<Section, number | null>>({
    library: countByFilter(library).all || null,
    volume: levelOf(referenceLufs),
    settings: null,
  });

  let body = $state<HTMLElement>();
  let drawer = $state<GameDetail>();
  /** Como o jogo chegou à gaveta. */
  let arrival = $state<Arrival>("still");

  /** A linha de um jogo na lista. */
  const rowOf = (game: GameKey) => body?.querySelector<HTMLElement>(`[data-game="${CSS.escape(game)}"]`);
  /** A capa dele, se ela está à vista. */
  function coverOf(game: GameKey): HTMLElement | null {
    const cover = rowOf(game)?.querySelector<HTMLElement>(".st-cover");
    const list = cover?.closest(".st-scroll")?.getBoundingClientRect();
    if (!cover || !list) return null;
    const { top, height } = cover.getBoundingClientRect();
    const middle = top + height / 2;
    return middle > list.top && middle < list.bottom ? cover : null;
  }
  const heroArt = () => drawer?.art() ?? null;

  /** A seção aberta recebe o foco, no menu. */
  export function focus() {
    body?.querySelector<HTMLElement>("[aria-current=page]")?.focus();
  }
  /** Quem tinha o foco pode ter sumido com a mudança. */
  function keepFocus() {
    if (document.activeElement === document.body) focus();
  }

  // O jogo da gaveta saiu da biblioteca, como um que foi desinstalado: ela fecha com ele.
  $effect(() => {
    if (selected === null || library.some(({ game }) => game === selected)) return;
    selected = null;
    keepFocus();
  });

  /** Vai aonde outra janela pediu. Se esta está nascendo (`opening`), já aparece lá, sem movimento nenhum. */
  export function visit(place: Place, opening: boolean) {
    if (place.type === "volume") {
      if (opening) section = "volume";
      else void go("volume");
    } else if (library.some(({ game }) => game === place.game)) {
      if (opening) void appearOn(place.game);
      else void openInLibrary(place.game);
    }
  }
  async function appearOn(game: GameKey) {
    selected = game;
    await tick();
    rowOf(game)?.focus();
  }

  /** Troca de seção: a página vem do lado do menu para onde o jogador foi. */
  async function go(next: Section) {
    if (next === section) return;
    await moveTo([placeOf(next) > placeOf(section) ? "down" : "up"], () => (section = next));
    keepFocus();
  }

  /**
   * Abre a gaveta: ela entra pela direita, e a capa clicada voa até ela. Com ela já aberta, nada voa: só o
   * jogo muda. Sem capa (as setas do teclado), na hora.
   */
  function open(game: GameKey, cover: HTMLElement | null = null) {
    const isOpen = detail !== undefined;
    if (isOpen && game === selected) return;
    const show = () => {
      arrival = !isOpen ? "drawer" : cover ? "swap" : "still";
      selected = game;
    };
    if (!isOpen) void moveTo(["open"], show, { from: cover, to: heroArt });
    else if (cover) void moveTo(["swap"], show, { to: heroArt });
    else show();
  }

  /** Abre um jogo com a linha dele à vista e em foco. De outra seção, a biblioteca vem junto. */
  async function openInLibrary(game: GameKey) {
    if (section === "library") {
      open(game, coverOf(game));
    } else {
      const show = () => {
        section = "library";
        arrival = "drawer";
        selected = game;
      };
      await moveTo(["open"], show, { to: heroArt });
    }
    rowOf(game)?.focus();
  }

  /**
   * Fecha a gaveta: ela volta pela direita, e a arte volta a ser a capa na lista. Quem estava nela continua na
   * linha do jogo ou, se ele saiu da lista, na própria lista.
   */
  async function close(update?: () => void) {
    const game = selected;
    if (!detail || game === null) return;
    const wasInside = body?.querySelector("aside")?.contains(document.activeElement);
    const art = update ? null : coverOf(game) && heroArt();
    const leave = () => {
      selected = null;
      update?.();
    };
    await moveTo(["close"], leave, art ? { from: art, to: () => coverOf(game) } : undefined);
    const back = rowOf(game) ?? body?.querySelector<HTMLElement>("[role=listbox]");
    if (wasInside) back?.focus({ preventScroll: true });
  }

  /** O jogador confirmou uma ação. Algo que não é jogo sai da biblioteca, e a gaveta dele fecha junto. */
  function act(action: Action, game: GameKey) {
    const tell = () => send({ type: action, game });
    if (action === "notAGame") void close(tell);
    else if (action === "isAGame") void moveTo(["swap"], tell);
    else tell();
  }
</script>

<!-- Esc fecha a gaveta, como qualquer painel lateral. -->
<svelte:window onkeydown={({ key }) => key === "Escape" && void close()} />

<div class="body st-fade" class:with-detail={detail} bind:this={body}>
  <nav class="side" aria-label="Seções">
    <div class="nav" style:--at={placeOf(section)}>
      <!-- O destaque da seção aberta desliza até a próxima. -->
      <span class="pill" aria-hidden="true"></span>
      {#each SECTIONS as { id, name, icon } (id)}
        <button type="button" class="item" aria-current={section === id ? "page" : undefined} onclick={() => void go(id)}>
          <Icon name={icon} />{name}<span class="n">{beside[id]}</span>
        </button>
      {/each}
    </div>
    <div class="side-foot">
      <StatusText {...describeStatus(sessions[0])} />
    </div>
  </nav>

  {#if section === "library"}
    <LibraryView {snapshot} games={library} {meter} {selected} onselect={open} onpickvolume={() => void go("volume")} />
  {:else if section === "volume"}
    <VolumeView
      games={library}
      {referenceLufs}
      chosen={settings.referenceChosen}
      {send}
      onopen={(game) => void openInLibrary(game)}
    />
  {:else}
    <SettingsView {settings} {referenceLufs} {version} {send} {onpresent} />
  {/if}
  {#if detail}
    {@const { game } = detail}
    <GameDetail
      game={detail}
      live={detailSession ? liveSound(detailSession, meter) : null}
      {referenceLufs}
      {arrival}
      {send}
      onconfirm={(action) => act(action, game)}
      onclose={() => void close()}
      bind:this={drawer}
    />
  {/if}
</div>

<style>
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
    transition: transform 0.34s var(--ease-settle);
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
