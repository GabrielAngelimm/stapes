<!--
  Capa do jogo: a arte que a Steam guarda da biblioteca, quando existe neste PC.
  Sem ela (ou se o arquivo some), um bloco com as iniciais numa cor derivada do jogo.
-->
<script lang="ts">
  import { convertFileSrc, isTauri } from "@tauri-apps/api/core";

  interface Props {
    game: string;
    title: string;
    /** Caminho local da arte, vindo do motor. */
    src?: string | null;
    large?: boolean;
  }
  let { game, title, src = null, large = false }: Props = $props();

  let failed = $state(false);
  // Uma capa nova (outro jogo na mesma linha) merece uma nova tentativa.
  $effect(() => {
    void src;
    failed = false;
  });

  const url = $derived(src && isTauri() && !failed ? convertFileSrc(src) : null);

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

<span class="st-cover" class:st-cover--lg={large} style:background={`hsl(${hue} 32% 30%)`} aria-hidden="true">
  {#if url}
    <img src={url} alt="" decoding="async" loading="lazy" onerror={() => (failed = true)} />
  {:else}
    {initials}
  {/if}
</span>

<style>
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    /* A arte vertical da Steam tem o título no alto: o recorte quadrado fica no meio-alto. */
    object-position: 50% 30%;
    display: block;
  }
</style>
