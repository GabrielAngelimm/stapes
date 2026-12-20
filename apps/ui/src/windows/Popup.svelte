<!--
  A moldura das duas janelas pequenas, o painel e o aviso: elas têm a altura do conteúdo. A janela já
  tem os cantos e a sombra do Windows 11, e o conteúdo a preenche. Se ele não cabe na tela, rola dentro
  dela. No navegador, fica no meio da página.
-->
<script lang="ts">
  import type { Snippet } from "svelte";

  import { fitWindow, isNative } from "../lib/native";

  /** `shown`: a janela está na tela. Quem a esconde é quem a abriu. */
  let { shown, children }: { shown: boolean; children: Snippet } = $props();
</script>

<main class={isNative ? "native" : "stage"}>
  <div {@attach shown && fitWindow}>
    {@render children()}
  </div>
</main>

<style>
  .stage {
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: var(--space-6) var(--space-4);
  }
  .native {
    height: 100vh;
    overflow: hidden auto;
    scrollbar-width: none;
    background: var(--surface);
  }
  .native :global(:is(.st-flyout, .st-toast)) {
    width: 100%;
    border-radius: 0;
    box-shadow: none;
  }
  /* Uma pergunta fica na borda de baixo da janela, e não na do conteúdo, que pode estar rolado. */
  .native :global(:is(.st-scrim, .st-sheet)) {
    position: fixed;
  }
</style>
