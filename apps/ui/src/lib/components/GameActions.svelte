<!--
  O que dá para fazer com um jogo: desligar ou ligar a proteção dele, e medi-lo de novo. Cada tecla
  diz o que faz, e todas perguntam antes, com o que muda para este jogo.
  A pergunta sobe no elemento posicionado que estiver em volta. Quem está em volta também pode fazer
  uma, com `asking`: "Não é um jogo" fica fora das teclas, porque quase nunca se usa.
-->
<script lang="ts">
  import { tick } from "svelte";

  import {
    NOT_A_GAME,
    describeBringingBack,
    describeRemeasuring,
    describeRemoving,
    describeTurningOff,
    describeTurningOn,
  } from "../format";
  import ActionSign, { type Action } from "./ActionSign.svelte";
  import ConfirmSheet from "./ConfirmSheet.svelte";

  interface Props {
    loudnessLufs: number | null;
    adjustmentDb: number;
    referenceLufs: number;
    /** Um programa que não é jogo só pode voltar a ser um. */
    isGame?: boolean;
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
    /** O jogador disse se isto é um jogo. */
    onisgame?: (isGame: boolean) => void;
    /** A pergunta aberta. */
    asking?: Action | null;
  }
  let {
    loudnessLufs,
    adjustmentDb,
    referenceLufs,
    isGame = true,
    ignored,
    playing,
    onignore,
    remeasure,
    onisgame,
    asking = $bindable(null),
  }: Props = $props();

  const game = $derived({ loudnessLufs, adjustmentDb });
  const protection = $derived<Action>(ignored ? "turnOn" : "turnOff");

  const WORDS: Record<Action, { name: string; about: string; question: string; confirm: string }> = {
    turnOff: {
      name: "Desligar a proteção",
      about: "O jogo toca no volume original",
      question: "Desligar a proteção deste jogo?",
      confirm: "Desligar",
    },
    turnOn: {
      name: "Ligar a proteção",
      about: "O Stapes volta a baixar, se for alto",
      question: "Ligar a proteção deste jogo?",
      confirm: "Ligar",
    },
    remeasure: {
      name: "Medir de novo",
      about: "Se você mudou o som dentro do jogo",
      question: "Medir este jogo de novo?",
      confirm: "Medir de novo",
    },
    notAGame: {
      name: NOT_A_GAME,
      about: "Sai da biblioteca",
      question: "Tirar da biblioteca?",
      confirm: "Tirar",
    },
    isAGame: {
      name: "É um jogo",
      about: "Volta para a biblioteca",
      question: "Trazer para a biblioteca?",
      confirm: "Trazer",
    },
  };

  /** Quem abriu a pergunta, para o foco voltar para lá. */
  let asker: Element | null = null;
  $effect.pre(() => {
    if (asking) asker = document.activeElement;
  });

  /** O que muda para este jogo, uma frase por linha. */
  function consequences(action: Action): [string, string] {
    switch (action) {
      case "turnOff":
        return describeTurningOff(game, referenceLufs, playing);
      case "turnOn":
        return describeTurningOn(game, referenceLufs, playing);
      case "remeasure":
        return describeRemeasuring(playing);
      case "notAGame":
        return describeRemoving(playing);
      case "isAGame":
        return describeBringingBack(ignored);
    }
  }

  function run(action: Action) {
    if (action === "remeasure") remeasure?.run();
    else if (action === "notAGame" || action === "isAGame") onisgame?.(action === "isAGame");
    else onignore(action === "turnOff");
  }

  function answer(action: Action, confirmed: boolean) {
    asking = null;
    if (confirmed) run(action);
    void tick().then(() => asker instanceof HTMLElement && asker.focus());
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

<div class="actions" inert={asking !== null}>
  {#if isGame}
    {@render pad(protection)}
    {#if remeasure}{@render pad("remeasure", remeasure.blocked)}{/if}
  {:else}
    {@render pad("isAGame")}
  {/if}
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
