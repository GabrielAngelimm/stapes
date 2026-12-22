<!--
  Capa do jogo, da biblioteca Steam deste PC: quadrada nas linhas, vertical no jogo em foco.
  Sem ela, um bloco com as iniciais numa cor derivada do jogo.
-->
<script lang="ts">
  import { gameImage, reveal } from "../image.svelte";
  import type { GameArt } from "../protocol";

  interface Props {
    game: string;
    title: string;
    art: GameArt;
    large?: boolean;
    /** Só carrega quando vai aparecer, para uma lista longa. Numa janela ainda escondida, isso seria tarde. */
    lazy?: boolean;
  }
  let { game, title, art, large = false, lazy = false }: Props = $props();

  const image = gameImage(() => [art.cover, art.banner]);

  const initials = $derived(
    title
      .replace(/[^\p{L}\p{N} ]/gu, "")
      .split(/\s+/)
      .filter((word) => word.length > 0 && !/^(of|the|de|da|do)$/i.test(word))
      .slice(0, 2)
      .map((word) => word[0]?.toUpperCase() ?? "")
      .join(""),
  );

  // Tons escuros e dessaturados: a capa nunca compete com o amarelo do Stapes.
  const hue = $derived([...game].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7));
</script>

<span class="st-cover" class:st-cover--lg={large} style:background={`hsl(${hue} 24% 28%)`} aria-hidden="true">
  {#if image.url}
    {#key image.url}
      <img
        class="st-reveal"
        src={image.url}
        alt=""
        decoding="async"
        loading={lazy ? "lazy" : "eager"}
        use:reveal
        onerror={image.fail}
      />
    {/key}
  {:else}
    {initials}
  {/if}
</span>
