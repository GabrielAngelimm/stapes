<script lang="ts">
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  import { PipeEngine, SampleEngine, type EngineLink } from "./lib/engine";
  import type { SessionView } from "./lib/protocol";
  import Flyout from "./views/Flyout.svelte";
  import Notice from "./views/Notice.svelte";

  /** Quanto tempo o aviso de abertura fica na tela. */
  const NOTICE_FOR_MS = 4000;

  const native = isTauri();
  // No app, o motor de verdade; no navegador (desenvolvimento), dados de exemplo.
  const engine: EngineLink = native ? new PipeEngine() : new SampleEngine();
  // Cada janela nativa mostra uma vista; no navegador, `#notice` abre a vista do aviso.
  const view = native ? getCurrentWindow().label : location.hash === "#notice" ? "notice" : "flyout";

  let panel = $state<HTMLElement | null>(null);
  let notice = $state<SessionView | null>(null);
  let referenceLufs = $state(-21);

  /** Ajusta a janela ao conteúdo e a posiciona acima do relógio. */
  const place = (element: HTMLElement) =>
    invoke("place_window", { height: Math.ceil(element.getBoundingClientRect().height) });

  // Painel: aparece ao abrir (salvo se o motor abriu a interface só para um aviso), reaparece
  // quando o ícone da bandeja é clicado e se esconde ao perder o foco.
  $effect(() => {
    if (!native || view !== "flyout" || !panel) return;
    const element = panel;
    const window = getCurrentWindow();
    let visible = false;

    const show = () => {
      visible = true;
      void place(element);
    };
    const resize = new ResizeObserver(() => {
      if (visible) void place(element);
    });
    resize.observe(element);
    void invoke<string>("launch_mode").then((mode) => {
      if (mode === "panel") show();
    });

    const stopShow = engine.onShowPanel(show);
    const stopFocus = window.onFocusChanged(({ payload: focused }) => {
      if (focused || !visible) return;
      visible = false;
      void window.hide();
    });
    return () => {
      resize.disconnect();
      stopShow();
      void stopFocus.then((stop) => stop());
    };
  });

  // Aviso: mostra o jogo que acabou de abrir por alguns segundos, sem tirar o foco do jogo.
  $effect(() => {
    if (view !== "notice") return;
    let hideTimer: ReturnType<typeof setTimeout> | undefined;
    const disconnect = engine.connect({
      snapshot: (snapshot) => (referenceLufs = snapshot.referenceLufs),
      meter: () => {},
    });
    const stop = engine.onGameOpened((session) => {
      notice = session;
      clearTimeout(hideTimer);
      hideTimer = setTimeout(() => {
        notice = null;
        if (native) void getCurrentWindow().hide();
      }, NOTICE_FOR_MS);
    });
    return () => {
      stop();
      disconnect();
      clearTimeout(hideTimer);
    };
  });

  // Quando o aviso termina de renderizar, a janela toma o tamanho dele e aparece.
  $effect(() => {
    if (native && view === "notice" && notice && panel) void place(panel);
  });
</script>

<main class:stage={!native} class:native>
  {#if view === "notice"}
    <div bind:this={panel}>
      {#if notice}
        <Notice session={notice} {referenceLufs} />
      {/if}
    </div>
  {:else}
    <div bind:this={panel}>
      <Flyout {engine} />
    </div>
  {/if}
</main>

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
