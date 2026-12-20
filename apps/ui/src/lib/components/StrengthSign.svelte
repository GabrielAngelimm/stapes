<!--
  A força da proteção, no mesmo escudo das ações: o contorno, meio escudo e o escudo inteiro. Dentro
  dele, as barras são o som que sobra: três, duas e uma.
-->
<script lang="ts">
  import type { Strength } from "../levels";
  import { SHIELD } from "./ActionSign.svelte";

  let { strength }: { strength: Strength } = $props();
</script>

<svg class="st-sign" viewBox="0 0 24 24" aria-hidden="true">
  {#if strength === "light"}
    <path class="tone" d={SHIELD} />
    <path class="bars" d="M8.5 10v4M12 7.5v9M15.5 10v4" />
  {:else if strength === "medium"}
    <path class="tone" d={SHIELD} />
    <path class="solid" d="M12 2.5 4.5 5.4v5.7c0 4.7 3 8.3 7.5 10.4z" />
    <path class="bars gap" d="M8.5 9v5" />
    <path class="bars" d="M15.5 9v5" />
  {:else}
    <path class="solid" d={SHIELD} />
    <path class="bars gap" d="M12 10v3.5" />
  {/if}
</svg>

<style>
  .solid {
    fill: currentColor;
  }
  /* Uma barra por cima do escudo cheio é um vão nele. */
  .gap {
    stroke: var(--face);
  }
</style>
