<script lang="ts">
  import { SampleEngine, type EngineLink } from "./lib/engine";
  import Flyout from "./views/Flyout.svelte";

  // No navegador (desenvolvimento) as telas usam dados de exemplo. No app, a ponte com o
  // motor substitui `SampleEngine` (próxima etapa da fase 2).
  const engine: EngineLink = new SampleEngine();
</script>

<main class="stage">
  <Flyout {engine} onopen={() => {}} />
</main>

<style>
  .stage {
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: 24px max(16px, env(safe-area-inset-left, 0px));
  }
</style>
