<script lang="ts">
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  import type { EngineLink } from "./lib/engine";
  import { DEFAULT_REFERENCE } from "./lib/levels";
  import type { SessionView } from "./lib/protocol";
  import Flyout from "./views/Flyout.svelte";
  import Main from "./views/Main.svelte";
  import Notice from "./views/Notice.svelte";

  /** Quanto tempo o aviso de abertura fica na tela. */
  const NOTICE_FOR_MS = 4000;
  /** Quanto antes de sumir o aviso começa a se apagar. */
  const NOTICE_FADE_MS = 160;
  /** Quanto o painel espera pelo estado do motor antes de aparecer mesmo assim. */
  const FIRST_STATE_WAIT_MS = 300;

  let { engine }: { engine: EngineLink } = $props();

  const native = isTauri();
  // Cada janela nativa mostra uma vista; no navegador, `#notice` e `#main` abrem as outras.
  const view = native
    ? getCurrentWindow().label
    : location.hash === "#notice"
      ? "notice"
      : location.hash === "#main"
        ? "main"
        : "flyout";

  let panel = $state<HTMLElement | null>(null);
  let notice = $state<SessionView | null>(null);
  let noticeLeaving = $state(false);
  let referenceLufs = $state(DEFAULT_REFERENCE);
  /** O painel já tem o que mostrar: o estado do motor chegou, ou cansou de esperar. */
  let ready = $state(false);
  /** O painel está na tela. No navegador, sempre. */
  let panelVisible = $state(!native);

  /** Ajusta a janela ao conteúdo e a posiciona acima do relógio. */
  const place = (element: HTMLElement) =>
    invoke("place_window", { height: Math.ceil(element.getBoundingClientRect().height) });

  const showPanel = () => {
    if (!panel) return;
    panelVisible = true;
    void place(panel);
  };

  // Painel: a janela só é criada quando o painel deve aparecer. Ela aparece quando chega o
  // estado do motor (sem piscar uma tela vazia), reaparece a cada clique na bandeja e se
  // esconde ao perder o foco.
  $effect(() => {
    if (!native || view !== "flyout") return;
    const window = getCurrentWindow();
    const waited = setTimeout(() => (ready = true), FIRST_STATE_WAIT_MS);
    const stopShow = engine.onShowPanel(showPanel);
    const stopFocus = window.onFocusChanged(({ payload: focused }) => {
      if (focused || !panelVisible) return;
      panelVisible = false;
      void window.hide();
    });
    return () => {
      clearTimeout(waited);
      stopShow();
      void stopFocus.then((stop) => stop());
    };
  });

  // Primeira vez: aparece assim que estiver pronto.
  $effect(() => {
    if (native && view === "flyout" && ready && panel) showPanel();
  });

  // O painel acompanha o tamanho do conteúdo enquanto está na tela.
  $effect(() => {
    if (!native || view !== "flyout" || !panel) return;
    const element = panel;
    const resize = new ResizeObserver(() => {
      if (panelVisible) void place(element);
    });
    resize.observe(element);
    return () => resize.disconnect();
  });

  // Aviso: mostra o jogo que acabou de abrir por alguns segundos, sem tirar o foco do jogo.
  $effect(() => {
    if (view !== "notice") return;
    let timers: ReturnType<typeof setTimeout>[] = [];
    const clearTimers = () => timers.forEach(clearTimeout);
    const disconnect = engine.connect({
      snapshot: (snapshot) => (referenceLufs = snapshot.referenceLufs),
    });
    const stop = engine.onGameOpened((session) => {
      clearTimers();
      notice = session;
      noticeLeaving = false;
      timers = [
        setTimeout(() => (noticeLeaving = true), NOTICE_FOR_MS - NOTICE_FADE_MS),
        setTimeout(() => {
          notice = null;
          if (native) void getCurrentWindow().hide();
        }, NOTICE_FOR_MS),
      ];
    });
    return () => {
      stop();
      disconnect();
      clearTimers();
    };
  });

  // Janela principal: aparece quando a biblioteca chega (ou cansou de esperar), sem piscar vazia.
  let mainShown = false;
  const showMain = () => {
    if (!native || mainShown) return;
    mainShown = true;
    const window = getCurrentWindow();
    void window.show().then(() => window.setFocus());
  };
  $effect(() => {
    if (view !== "main") return;
    const waited = setTimeout(showMain, FIRST_STATE_WAIT_MS);
    return () => clearTimeout(waited);
  });

  // Quando o aviso termina de renderizar, a janela toma o tamanho dele e aparece.
  $effect(() => {
    if (native && view === "notice" && notice && panel) void place(panel);
  });
</script>

{#if view === "main"}
  <Main {engine} onready={showMain} />
{:else}
<main class:stage={!native} class:native>
  {#if view === "notice"}
    <div bind:this={panel}>
      {#if notice}
        {#key notice.id}
          <Notice session={notice} {referenceLufs} leaving={noticeLeaving} />
        {/key}
      {/if}
    </div>
  {:else}
    <div bind:this={panel}>
      <Flyout {engine} visible={panelVisible} onsnapshot={() => (ready = true)} />
    </div>
  {/if}
</main>
{/if}

<style>
  .stage {
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: 24px max(16px, env(safe-area-inset-left, 0px));
  }
  /* A janela já tem cantos e sombra do Windows 11: o conteúdo preenche a janela. */
  .native :global(.st-flyout),
  .native :global(.st-toast) {
    width: 100%;
    border-radius: 0;
    box-shadow: none;
  }
  :global(html:has(.native)),
  :global(body:has(.native)) {
    overflow: hidden;
    background: var(--surface);
  }
</style>
