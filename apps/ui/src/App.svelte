<script lang="ts">
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  import { PipeEngine, SampleEngine, type EngineLink } from "./lib/engine";
  import Flyout from "./views/Flyout.svelte";

  /** Depois deste tempo escondida, a interface fecha e devolve a memória (ADR 0001). */
  const IDLE_EXIT_MS = 10 * 60 * 1000;

  const native = isTauri();
  // No app, o motor de verdade; no navegador (desenvolvimento), dados de exemplo.
  const engine: EngineLink = native ? new PipeEngine() : new SampleEngine();

  let panel = $state<HTMLElement | null>(null);

  // Na janela nativa: ajusta a altura ao conteúdo, posiciona acima do relógio, esconde ao perder
  // o foco, reaparece quando o ícone da bandeja é clicado e fecha depois de um tempo escondida.
  $effect(() => {
    if (!native || !panel) return;
    const element = panel;
    const window = getCurrentWindow();
    let visible = false;
    let idleExit: ReturnType<typeof setTimeout> | undefined;

    const place = () => {
      clearTimeout(idleExit);
      visible = true;
      void invoke("place_panel", { height: Math.ceil(element.getBoundingClientRect().height) });
    };
    const resize = new ResizeObserver(() => {
      if (visible) place();
    });
    resize.observe(element);
    place();

    const stopShow = engine.onShowPanel(place);
    const stopFocus = window.onFocusChanged(({ payload: focused }) => {
      if (focused || !visible) return;
      visible = false;
      void window.hide();
      idleExit = setTimeout(() => void invoke("quit_interface"), IDLE_EXIT_MS);
    });
    return () => {
      resize.disconnect();
      stopShow();
      clearTimeout(idleExit);
      void stopFocus.then((stop) => stop());
    };
  });
</script>

<main class:stage={!native} class:native>
  <div bind:this={panel}>
    <Flyout {engine} onopen={() => {}} />
  </div>
</main>

<style>
  .stage {
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: 24px max(16px, env(safe-area-inset-left, 0px));
  }
  /* A janela já tem cantos e sombra do Windows 11: o painel preenche a janela. */
  .native :global(.st-flyout) {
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
