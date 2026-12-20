<!--
  O desenho de cada ação sobre um jogo. O escudo é a proteção e as três barras, o som: com elas
  dentro, ele está protegido; riscado, não está. Medir de novo dá a volta no som.
-->
<script lang="ts" module>
  export type Action = "turnOff" | "turnOn" | "remeasure";
</script>

<script lang="ts">
  let { action }: { action: Action } = $props();

  const SHIELD = "M12 2.5 4.5 5.4v5.7c0 4.7 3 8.3 7.5 10.4 4.5-2.1 7.5-5.7 7.5-10.4V5.4z";
  const id = $props.id();
</script>

<svg class="st-sign" viewBox="0 0 24 24" aria-hidden="true">
  {#if action === "turnOff"}
    <!-- O risco abre um vão no escudo, em qualquer cor de fundo. -->
    <mask id="{id}-gap" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24">
      <rect width="24" height="24" fill="#fff" stroke="none" />
      <path d="M2.2 4.6 19.4 21.8" stroke="#000" stroke-width="3" />
    </mask>
    <path class="tone" d={SHIELD} mask="url(#{id}-gap)" />
    <path class="slash" d="M3.6 3.6 20.4 20.4" />
  {:else if action === "turnOn"}
    <path class="tone" d={SHIELD} />
    <path class="bars" d="M8.5 10v4M12 7.5v9M15.5 9.5v5" />
  {:else}
    <path class="turn" d="M20.5 12a8.5 8.5 0 1 1-2.6-6.1M18.2 2.4v3.8h-3.8" />
    <path class="bars" d="M8.5 10.5v3M12 8v8M15.5 9.8v4.4" />
  {/if}
</svg>
