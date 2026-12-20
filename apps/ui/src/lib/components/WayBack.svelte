<!-- Tira o ajuste que o jogador fez num jogo. O foco vai para a capa, porque esta frase some com o ajuste. -->
<script lang="ts">
  import type { GameTuning } from "../tuning.svelte";

  let { tuning }: { tuning: GameTuning } = $props();

  function goBack({ currentTarget }: MouseEvent & { currentTarget: HTMLElement }) {
    currentTarget.closest("section")?.querySelector<HTMLElement>('[role="slider"]')?.focus({ preventScroll: true });
    tuning.choose(0);
  }
</script>

<button class="st-link" type="button" onclick={goBack}>Voltar para {tuning.wayBack}</button>
