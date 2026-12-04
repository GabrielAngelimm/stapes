<!--
  "Nunca baixar este jogo": para quem quer um jogo acima do próprio volume, como um competitivo.
  Tirar a proteção pede confirmação, com o que muda escrito. Devolver não pede: é o lado seguro.
-->
<script lang="ts">
  import { describeLouder, formatLevel } from "../format";
  import { isLouder } from "../levels";

  interface Props {
    loudnessLufs: number | null;
    referenceLufs: number;
    ignored: boolean;
    /** O jogo está tocando agora, então o som dele sobe na hora. */
    playing: boolean;
    /** Sem fundo, onde o botão divide espaço com o que o jogador olha primeiro. */
    quiet?: boolean;
    onchange: (ignored: boolean) => void;
  }
  let { loudnessLufs, referenceLufs, ignored, playing, quiet = false, onchange }: Props = $props();

  let asking = $state(false);
  /** O jogador já usou o botão: o foco acompanha o que aparece no lugar dele. */
  let used = false;
  const follow = (node: HTMLElement) => {
    if (used) node.focus();
  };

  /** Um jogo que já é mais baixo não precisa da opção: o Stapes não mexe nele. */
  const useful = $derived(loudnessLufs === null || isLouder(loudnessLufs, referenceLufs));

  const consequence = $derived.by(() => {
    if (loudnessLufs === null) {
      const now = playing ? "O jogo volta ao volume dele agora" : "Ele vai tocar no volume dele";
      return `${now}. Ainda não foi medido, então pode ser alto demais.`;
    }
    const level = formatLevel(loudnessLufs);
    const now = playing ? `O jogo sobe para ${level} agora` : `Ele vai tocar em ${level}`;
    return `${now}, ${describeLouder(loudnessLufs - referenceLufs)} que o seu volume. Se um dia abrir alto demais, o Stapes não baixa.`;
  });

  function ask(open: boolean) {
    used = true;
    asking = open;
  }
  function change(next: boolean) {
    ask(false);
    onchange(next);
  }
  /** Esc responde a pergunta, sem fechar o painel ou o detalhe em volta dela. */
  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    event.stopPropagation();
    ask(false);
  }
</script>

{#if ignored}
  <button class="st-btn wide" class:st-btn--quiet={quiet} class:quiet type="button" use:follow onclick={() => change(false)}>Voltar a proteger</button>
{:else if asking}
  <div class="ask st-rise" role="alertdialog" aria-labelledby="never-lower" aria-describedby="never-lower-effect" tabindex="-1" {onkeydown}>
    <p class="heading" id="never-lower">Nunca baixar este jogo?</p>
    <p class="caption muted" id="never-lower-effect">{consequence}</p>
    <div class="answers">
      <button class="st-btn st-btn--primary" type="button" onclick={() => change(true)}>Nunca baixar</button>
      <button class="st-btn" type="button" use:follow onclick={() => ask(false)}>Cancelar</button>
    </div>
  </div>
{:else if useful}
  <button class="st-btn wide" class:st-btn--quiet={quiet} class:quiet type="button" use:follow onclick={() => ask(true)}>Nunca baixar este jogo</button>
{/if}

<style>
  .wide {
    width: 100%;
  }
  /* Sem fundo, o respiro do botão somaria com o do cartão. */
  .quiet {
    margin-block: calc(-1 * var(--space-1)) calc(-1 * var(--space-2));
  }
  .ask {
    display: grid;
    gap: var(--space-1);
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--ground);
  }
  .ask p {
    text-wrap: pretty;
  }
  .answers {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-2);
    margin-top: var(--space-2);
  }
</style>
