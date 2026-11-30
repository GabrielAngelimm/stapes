<!--
  Capa do jogo. Por enquanto, um bloco com as iniciais numa cor derivada do jogo;
  na fase 3 entra a arte da biblioteca Steam.
-->
<script lang="ts">
  interface Props {
    game: string;
    title: string;
    large?: boolean;
  }
  let { game, title, large = false }: Props = $props();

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

<span
  class="st-cover"
  class:st-cover--lg={large}
  style:background={`hsl(${hue} 32% 30%)`}
  aria-hidden="true">{initials}</span>
