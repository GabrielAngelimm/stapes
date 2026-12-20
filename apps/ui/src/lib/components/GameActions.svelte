<!--
  O que dá para fazer com um jogo: desligar ou ligar a proteção dele, e medi-lo de novo. Cada tecla
  diz o que faz, e todas perguntam antes, com o que muda para este jogo.
  A pergunta sobe no elemento posicionado que estiver em volta.
-->
<script lang="ts">
  import { tick } from "svelte";

  import { describeRemeasuring, describeTurningOff, describeTurningOn } from "../format";
  import ActionSign, { type Action } from "./ActionSign.svelte";
  import ConfirmSheet from "./ConfirmSheet.svelte";

  interface Props {
    loudnessLufs: number | null;
    adjustmentDb: number;
    referenceLufs: number;
    /** A proteção deste jogo está desligada. */
    ignored: boolean;
    /** O jogo está aberto agora, então o que muda vale na hora. */
    playing: boolean;
    onignore: (ignored: boolean) => void;
    /** Só onde há lugar para as duas: no painel da bandeja, fica a que se usa jogando. */
    remeasure?: {
      /** Por que não dá para medir de novo agora, ou `null` se dá. */
      blocked: string | null;
      run: () => void;
    };
  }
  let { loudnessLufs, adjustmentDb, referenceLufs, ignored, playing, onignore, remeasure }: Props = $props();

  const game = $derived({ loudnessLufs, adjustmentDb });
  const protection = $derived<Action>(ignored ? "turnOn" : "turnOff");

  const WORDS: Record<Action, { name: string; about: string; question: string; confirm: string }> = {
    turnOff: {
      name: "Desligar a proteção",
      about: "Ele toca no volume original",
      question: "Desligar a proteção deste jogo?",
      confirm: "Desligar",
    },
    turnOn: {
      name: "Ligar a proteção",
      about: "O Stapes volta a baixá-lo, se for alto",
      question: "Ligar a proteção deste jogo?",
      confirm: "Ligar",
    },
    remeasure: {
      name: "Medir de novo",
      about: "Se você mudou o som dentro do jogo",
      question: "Medir este jogo de novo?",
      confirm: "Medir de novo",
    },
  };

  let asking = $state<Action | null>(null);
  let actions = $state<HTMLElement | null>(null);

  /** O que muda para este jogo, uma frase por linha. */
  function consequences(action: Action): [string, string] {
    if (action === "turnOff") return describeTurningOff(game, referenceLufs, playing);
    if (action === "turnOn") return describeTurningOn(game, referenceLufs, playing);
    return describeRemeasuring(playing);
  }

  /** Responde a pergunta e devolve o foco para a tecla que a abriu, que pode ter mudado de nome. */
  function answer(action: Action, confirmed: boolean) {
    asking = null;
    if (confirmed) {
      if (action === "remeasure") remeasure?.run();
      else onignore(action === "turnOff");
    }
    const place = action === "remeasure" ? 1 : 0;
    void tick().then(() => actions?.querySelectorAll("button")[place]?.focus());
  }
</script>

{#snippet pad(action: Action, blocked: string | null = null)}
  <button class="st-pad" type="button" disabled={blocked !== null} onclick={() => (asking = action)}>
    <ActionSign {action} />
    <span>
      <span class="st-pad__name">{WORDS[action].name}</span>
      <span class="st-pad__about">{blocked ?? WORDS[action].about}</span>
    </span>
  </button>
{/snippet}

<div class="actions" inert={asking !== null} bind:this={actions}>
  {@render pad(protection)}
  {#if remeasure}{@render pad("remeasure", remeasure.blocked)}{/if}
</div>

{#if asking}
  {@const action = asking}
  <ConfirmSheet
    {action}
    question={WORDS[action].question}
    lines={consequences(action)}
    confirm={WORDS[action].confirm}
    onanswer={(confirmed) => answer(action, confirmed)}
  />
{/if}

<style>
  .actions {
    display: grid;
    gap: var(--space-2);
  }
</style>
