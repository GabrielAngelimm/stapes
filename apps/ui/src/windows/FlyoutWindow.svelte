<!--
  A janela do painel da bandeja. Ela só nasce quando o jogador clica no ícone, aparece quando tem o que
  mostrar, sem piscar vazia, e se esconde com Esc ou ao perder o foco.
-->
<script lang="ts">
  import type { EngineLink } from "../lib/engine";
  import { hideWindow, isNative, onFocusLost, openMain } from "../lib/native";
  import { EngineState } from "../lib/state.svelte";
  import Waiting from "../views/Waiting.svelte";
  import Flyout from "../views/flyout/Flyout.svelte";
  import Popup from "./Popup.svelte";

  let { engine }: { engine: EngineLink } = $props();

  /** Quanto dura, no máximo, um clique no ícone da bandeja. */
  const CLICK_MS = 400;

  /** O painel está na tela. No navegador, sempre. */
  let visible = $state(!isNative);
  /** Quando ele se escondeu por perder o foco. */
  let leftAt = -Infinity;
  // svelte-ignore state_referenced_locally
  const stapes = new EngineState(engine, {
    showPanel() {
      // Um clique no ícone com o painel aberto: apertar já o escondeu, e soltar não o traz de volta.
      if (performance.now() - leftAt > CLICK_MS) visible = true;
    },
  });
  const ready = $derived(stapes.snapshot !== null || stapes.outdated || stapes.late);

  $effect(() => {
    if (ready) visible = true;
  });
  function hide() {
    if (!visible || !isNative) return;
    visible = false;
    hideWindow();
  }
  $effect(() =>
    onFocusLost(() => {
      if (visible) leftAt = performance.now();
      hide();
    }),
  );
  $effect(() => stapes.watchSound(visible));
</script>

<svelte:window onkeydown={({ key }) => key === "Escape" && hide()} />

<Popup shown={visible}>
  {#if stapes.snapshot}
    <Flyout
      snapshot={stapes.snapshot}
      meter={stapes.meter}
      {visible}
      send={(message) => engine.send(message)}
      onopen={openMain}
    />
  {:else if ready}
    <div class="st-flyout" role="dialog" aria-label="Stapes"><Waiting outdated={stapes.outdated} /></div>
  {/if}
</Popup>
