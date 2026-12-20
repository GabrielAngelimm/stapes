<!--
  O estado de um jogo num desenho, para entender a lista de relance. O escudo é a proteção: com as
  barras em amarelo, o Stapes baixa o jogo; com o sinal de certo, não precisa; com o medidor zerado,
  ainda não sabe o volume dele; riscado, está desligada. A alavanca é o ajuste do jogador. Onde o Stapes
  não muda nada, o desenho é mais apagado.
-->
<script lang="ts">
  import type { StateSign } from "../library";
  import ActionSign, { SHIELD } from "./ActionSign.svelte";

  let { sign }: { sign: StateSign } = $props();
</script>

{#if sign === "unprotected"}
  <ActionSign action="turnOff" />
{:else if sign === "notAGame"}
  <ActionSign action="notAGame" />
{:else}
  <svg class="st-sign" class:quiet={sign === "fine" || sign === "unmeasured"} viewBox="0 0 24 24" aria-hidden="true">
    {#if sign === "adjusted"}
      <path d="M2.5 12h5M16.5 12h5" />
      <path class="tone" d="M7.5 4.5h9v15h-9z" />
      <path class="bars lit" d="M12 8v8" />
    {:else}
      <path class="tone" d={SHIELD} />
      {#if sign === "lowered"}
        <path class="bars lit" d="M8.5 10v4M12 7.5v9M15.5 9.5v5" />
      {:else if sign === "fine"}
        <path class="bars" d="m8.2 11.8 2.8 2.8 5-5.2" />
      {:else}
        <path class="bars" d="M8.5 11v2M12 11v2M15.5 11v2" />
      {/if}
    {/if}
  </svg>
{/if}

<style>
  .quiet {
    color: var(--ink-muted);
  }
  .lit {
    stroke: var(--muff-ink);
  }
</style>
