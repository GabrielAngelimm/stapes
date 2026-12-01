<!--
  Barra de título da janela principal, no lugar da do Windows: arrasta a janela, dois cliques
  maximizam, e os três botões ficam onde o jogador espera.
-->
<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  import Icon from "./Icon.svelte";
  import Mark from "./Mark.svelte";

  let { onclose }: { onclose?: () => void } = $props();

  const native = isTauri();
  let maximized = $state(false);

  $effect(() => {
    if (!native) return;
    const window = getCurrentWindow();
    const update = () => void window.isMaximized().then((value) => (maximized = value));
    update();
    const stop = window.onResized(update);
    return () => void stop.then((unlisten) => unlisten());
  });

  const minimize = () => native && void getCurrentWindow().minimize();
  const toggleMaximize = () => native && void getCurrentWindow().toggleMaximize();
  const close = () => {
    onclose?.();
    if (native) void getCurrentWindow().close();
  };
</script>

<header class="titlebar" data-tauri-drag-region>
  <span class="mark" data-tauri-drag-region><Mark size={16} /></span>
  <span class="caption name" data-tauri-drag-region>Stapes</span>
  <span class="grow" data-tauri-drag-region></span>
  <button class="wc" type="button" aria-label="Minimizar" onclick={minimize}><Icon name="minus" /></button>
  <button class="wc" type="button" aria-label={maximized ? "Restaurar" : "Maximizar"} onclick={toggleMaximize}>
    <Icon name={maximized ? "restore" : "maximize"} />
  </button>
  <button class="wc close" type="button" aria-label="Fechar" onclick={close}><Icon name="close" /></button>
</header>

<style>
  .titlebar {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    height: 36px;
    padding-left: 14px;
    background: var(--surface);
    border-bottom: 1px solid var(--line);
    user-select: none;
  }
  .mark {
    display: grid;
  }
  .mark :global(svg) {
    pointer-events: none;
  }
  .name {
    color: var(--ink-muted);
  }
  .grow {
    flex: 1;
    align-self: stretch;
  }
  .wc {
    display: grid;
    place-items: center;
    width: 46px;
    height: 36px;
    border: 0;
    padding: 0;
    background: transparent;
    color: var(--ink-muted);
  }
  .wc:hover {
    background: var(--surface-raised);
    color: var(--ink);
  }
  .wc:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  /* O vermelho do Windows: é o que o jogador procura para fechar. */
  .close:hover {
    background: #c42b1c;
    color: #ffffff;
  }
</style>
