<!--
  "Nunca baixar este jogo": para quem quer um jogo acima do próprio volume, como um competitivo.
  Tirar a proteção pede confirmação, com o que muda escrito. Devolver não pede: é o lado seguro.
  A pergunta sobe por cima da linha, e nada em volta sai do lugar.
-->
<script lang="ts">
  import { tick } from "svelte";

  import { describeLouder, formatLevel } from "../format";
  import { isLouder } from "../levels";
  import { sheet } from "../motion";

  interface Props {
    loudnessLufs: number | null;
    referenceLufs: number;
    ignored: boolean;
    /** O jogo está tocando agora, então o som dele sobe na hora. */
    playing: boolean;
    /** Só o nome da ação: no painel, o que importa vem antes. */
    brief?: boolean;
    onchange: (ignored: boolean) => void;
  }
  let { loudnessLufs, referenceLufs, ignored, playing, brief = false, onchange }: Props = $props();

  let asking = $state(false);
  let row = $state<HTMLButtonElement | null>(null);

  /** Um jogo que já é mais baixo não precisa da opção: o Stapes não mexe nele. */
  const useful = $derived(loudnessLufs === null || isLouder(loudnessLufs, referenceLufs));

  const offer = $derived(
    ignored
      ? { name: "Voltar a proteger", effect: "O jogo volta a ser baixado até o seu volume." }
      : { name: "Nunca baixar este jogo", effect: "Para ouvir este jogo acima do seu volume." },
  );

  /** O que muda, uma frase por linha. */
  const consequence = $derived.by(() => {
    if (loudnessLufs === null)
      return [
        playing ? "O jogo volta ao volume dele agora." : "Ele vai tocar no volume dele.",
        "Ainda não foi medido: pode ser alto demais.",
      ];
    const level = formatLevel(loudnessLufs);
    return [
      `${playing ? `Sobe para ${level} agora` : `Vai tocar em ${level}`}, ${describeLouder(loudnessLufs - referenceLufs)}.`,
      "Se um dia abrir alto demais, o Stapes não baixa.",
    ];
  });

  const focus = (node: HTMLElement) => node.focus();
  /** Responde a pergunta e devolve o foco para a linha de onde ela saiu. */
  function answer(never: boolean) {
    asking = false;
    if (never) onchange(true);
    void tick().then(() => row?.focus());
  }
  /** Esc responde a pergunta, sem fechar o painel ou o detalhe em volta dela. */
  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    event.stopPropagation();
    answer(false);
  }
</script>

{#if ignored || useful}
  <div class="never">
    <button
      class="st-act"
      class:st-act--quiet={brief}
      type="button"
      inert={asking}
      bind:this={row}
      onclick={() => (ignored ? onchange(false) : (asking = true))}
    >
      <span>{offer.name}</span>
      {#if !brief}<span class="caption">{offer.effect}</span>{/if}
    </button>
    {#if asking}
      <div
        class="ask"
        role="alertdialog"
        aria-labelledby="never-lower"
        aria-describedby="never-lower-effect"
        tabindex="-1"
        transition:sheet
        {onkeydown}
      >
        <p class="heading" id="never-lower">Nunca baixar este jogo?</p>
        <p class="caption muted st-lines" id="never-lower-effect">
          {#each consequence as line (line)}<span>{line}</span>{/each}
        </p>
        <div class="answers">
          <button class="st-btn st-btn--primary" type="button" onclick={() => answer(true)}>Nunca baixar</button>
          <button class="st-btn" type="button" use:focus onclick={() => answer(false)}>Cancelar</button>
        </div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .never {
    position: relative;
  }
  .ask {
    position: absolute;
    inset: auto 0 0;
    z-index: 1;
    display: grid;
    gap: var(--space-1);
    padding: var(--space-2) var(--inset) var(--inset);
    background: var(--ground);
    outline: none;
  }
  /* O que fica atrás some aos poucos, em vez de ser cortado no meio. */
  .ask::before {
    content: "";
    position: absolute;
    inset: auto 0 100%;
    height: 38px;
    background: linear-gradient(to top, var(--ground) 60%, transparent);
    pointer-events: none;
  }
  .answers {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-2);
    margin-top: var(--space-3);
  }
</style>
