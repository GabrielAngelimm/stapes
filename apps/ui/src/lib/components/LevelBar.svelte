<!--
  O volume de um jogo numa lista, de 0 a 100: osso é o que sai, amarelo é o que o Stapes tira.
  Empilhadas, as barras usam a mesma escala e comparam um jogo com o outro, e a tela desenha por cima a
  linha do volume do jogador. Sem medição, a barra fica vazia, e quando ela termina, a barra cresce.
-->
<script lang="ts">
  import { LEVEL_MAX, type GameVolume } from "../levels";
  import { grow } from "../motion";

  let { volume }: { volume: GameVolume | null } = $props();
  const share = (level: number) => `${(100 * level) / LEVEL_MAX}%`;
</script>

<span class="st-bar" aria-hidden="true">
  {#if volume}
    <i class="cut" style:width={share(volume.original)} in:grow></i>
    <i class="out" style:width={share(volume.playing)} in:grow></i>
  {/if}
</span>
