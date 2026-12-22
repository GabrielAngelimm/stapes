<!-- Tira o ajuste que o jogador fez num jogo. O foco vai para a capa, porque esta frase some com o ajuste. -->
<script lang="ts">
  import { focusCap } from "../fader";
  import type { GameTuning } from "../tuning.svelte";

  let { tuning }: { tuning: GameTuning } = $props();
</script>

<button
  class="st-link"
  type="button"
  onclick={({ currentTarget }) => {
    focusCap(currentTarget);
    tuning.choose(0);
  }}
>
  Voltar para {tuning.wayBack}
</button>
