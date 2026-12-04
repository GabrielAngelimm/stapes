<!--
  O volume de um jogo numa lista, de 0 a 100: osso é o que sai, amarelo é o que o Stapes tira.
  Empilhadas, as barras usam a mesma escala e comparam um jogo com o outro.
-->
<script lang="ts">
  import { LEVEL_MAX, type GameVolume } from "../levels";

  interface Props {
    volume: GameVolume;
    /** Marca o volume do jogador na barra. Sem ele, a tela desenha a própria linha. */
    yourLevel?: number;
  }
  let { volume, yourLevel }: Props = $props();
  const share = (level: number) => `${(100 * level) / LEVEL_MAX}%`;
</script>

<span class="st-bar" aria-hidden="true">
  <i class="cut" style:width={share(volume.original)}></i>
  <i class="out" style:width={share(volume.playing)}></i>
  {#if yourLevel !== undefined}<i class="mark" style:left={share(yourLevel)}></i>{/if}
</span>
