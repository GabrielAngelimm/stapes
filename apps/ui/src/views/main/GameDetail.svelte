<!--
  O detalhe de um jogo, uma gaveta à direita da biblioteca: a arte inteira, com o título na luz que sai dela, e a
  ficha do jogo embaixo. A arte fica parada: só a ficha rola.
-->
<script lang="ts" module>
  /** Como o jogo chegou: com a gaveta, no lugar de outro com ela já aberta, ou na hora. */
  export type Arrival = "drawer" | "swap" | "still";
</script>

<script lang="ts">
  import type { Action } from "../../lib/actions";
  import Icon from "../../lib/components/Icon.svelte";
  import type { LibraryEntry } from "../../lib/game";
  import { gameImage, reveal } from "../../lib/image.svelte";
  import type { Sound } from "../../lib/levels";
  import { fade } from "../../lib/motion";
  import type { ToEngine } from "../../lib/protocol";
  import GameFile from "./GameFile.svelte";

  interface Props {
    game: LibraryEntry;
    /** O som de agora, se o jogo está aberto. */
    live: Sound | null;
    referenceLufs: number;
    arrival: Arrival;
    send: (message: ToEngine) => void;
    /** O jogador confirmou uma ação sobre o jogo. */
    onconfirm: (action: Action) => void;
    onclose: () => void;
  }
  let { game, live, referenceLufs, arrival, send, onconfirm, onclose }: Props = $props();

  const banner = gameImage(() => [game.art.banner]);
  let detail = $state<HTMLElement>();
  /** A arte deste jogo, e não a do anterior, que ainda está sumindo. */
  export const art = () => detail?.querySelector<HTMLElement>(".art img:not([inert]), .st-cover") ?? null;
  /** Na troca, a gaveta inteira já se dissolve. Pelo teclado, só a arte: a nova ainda vai abrir. */
  const leaving = $derived({ duration: arrival === "swap" ? 0 : 300 });
</script>

<aside class="detail" aria-label={game.title} bind:this={detail}>
  {#if banner.url}
    <!-- A arte de outro jogo surge por cima da antiga, sem um instante vazio. -->
    <div class="hero">
      {#key banner.url}
        <div class="light" aria-hidden="true" out:fade={leaving}>
          <img class="st-reveal" src={banner.url} alt="" decoding="async" use:reveal />
        </div>
      {/key}
      <div class="art">
        {#key banner.url}
          <img class="st-reveal" src={banner.url} alt="" decoding="async" use:reveal onerror={banner.fail} out:fade={leaving} />
        {/key}
      </div>
    </div>
  {/if}

  <!-- Cada jogo tem a própria ficha: o volume em mãos e a pergunta aberta de um nunca passam para outro. -->
  {#key game.game}
    <GameFile
      {game}
      {live}
      {referenceLufs}
      covered={!banner.url}
      settling={arrival === "drawer"}
      {send}
      {onconfirm}
    />
  {/key}

  <button class="close" class:over-art={banner.url} type="button" aria-label="Fechar o detalhe" onclick={onclose}>
    <Icon name="close" />
  </button>
</aside>

<style>
  .detail {
    --inset: 20px;
    position: relative;
    z-index: 0;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--surface);
    border-left: 1px solid var(--line);
    overflow: hidden;
  }
  /* A arte inteira, sem nada por cima, na proporção da arte da Steam. Ela acaba numa divisão limpa, e a
     luz dela começa ali: é a mesma imagem refletida e desfocada, que some no fundo atrás do título. */
  .hero {
    flex: none;
    position: relative;
    aspect-ratio: 460 / 215;
  }
  .art {
    display: grid;
    height: 100%;
  }
  .art img {
    grid-area: 1 / 1;
    display: block;
    width: 100%;
    height: 100%;
    min-height: 0;
    object-fit: cover;
  }
  .light {
    position: absolute;
    z-index: -1;
    inset: 100% 0 auto;
    height: 150px;
    overflow: clip;
    /* O título fica em cima dela, e tem que ser lido com qualquer jogo. */
    mask-image: linear-gradient(
      to bottom,
      rgb(0 0 0 / 50%),
      rgb(0 0 0 / 39%) 20%,
      rgb(0 0 0 / 29%) 40%,
      rgb(0 0 0 / 17%) 62%,
      rgb(0 0 0 / 6%) 84%,
      transparent
    );
    pointer-events: none;
  }
  /* Passa das bordas para o desfoque não as clarear. */
  .light img {
    position: absolute;
    inset: -40px;
    width: calc(100% + 80px);
    height: calc(100% + 80px);
    object-fit: cover;
    transform: scaleY(-1);
    filter: blur(22px) saturate(1.35);
  }
  /* Numa janela baixa, a arte cede um pouco da altura para o resto caber. */
  @media (height < 640px) {
    .hero {
      aspect-ratio: auto;
      height: 17vh;
    }
  }

  .close {
    position: absolute;
    top: var(--space-2);
    right: var(--space-2);
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    padding: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--ink-muted);
    transition:
      background-color 0.14s,
      color 0.14s;
  }
  .close:hover {
    background: var(--control);
    color: var(--ink);
  }
  /* Sobre a arte, que pode ser de qualquer cor, o botão leva o próprio fundo. */
  .close.over-art {
    background: rgb(15 17 19 / 72%);
    color: #f3efe6;
  }
  .close.over-art:hover {
    background: rgb(15 17 19 / 92%);
  }
</style>
