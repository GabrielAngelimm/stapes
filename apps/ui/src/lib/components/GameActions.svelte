<!--
  O que dá para fazer com um jogo. Cada tecla diz o que faz, e todas perguntam antes, com o que muda
  para ele. A pergunta sobe no elemento posicionado que estiver em volta. Quem está em volta também
  pode fazer uma, com `asking`: "Não é um jogo" fica longe das teclas, porque quase nunca se usa.
-->
<script lang="ts">
  import { tick } from "svelte";

  import { ACTIONS, blockedBy, consequences, type Action } from "../actions";
  import type { Game } from "../game";
  import ActionSign from "./ActionSign.svelte";
  import ConfirmSheet from "./ConfirmSheet.svelte";

  interface Props {
    game: Game;
    referenceLufs: number;
    /** As que aparecem aqui, cada uma numa tecla. */
    actions: Action[];
    /** A pergunta aberta. */
    asking?: Action | null;
    onconfirm: (action: Action) => void;
  }
  let { game, referenceLufs, actions, asking = $bindable(null), onconfirm }: Props = $props();

  /** Quem abriu a pergunta, para o foco voltar para lá. */
  let asker: Element | null = null;
  $effect.pre(() => {
    if (asking) asker = document.activeElement;
  });

  function answer(action: Action, confirmed: boolean) {
    asking = null;
    if (confirmed) onconfirm(action);
    void tick().then(() => asker instanceof HTMLElement && asker.focus());
  }
</script>

<!-- O foco continua na tecla usada: a que liga e a que desliga são a mesma (sem chave), e a que não dá para
     usar de novo só se apaga. -->
<div class="actions" inert={asking !== null}>
  {#each actions as action}
    {@const blocked = blockedBy(action, game)}
    <button
      class="st-pad"
      type="button"
      aria-disabled={blocked !== null}
      onclick={() => blocked === null && (asking = action)}
    >
      <ActionSign {action} />
      <span>
        <span class="st-pad__name">{ACTIONS[action].name}</span>
        <span class="st-pad__about">{blocked ?? ACTIONS[action].about}</span>
      </span>
    </button>
  {/each}
</div>

{#if asking}
  {@const action = asking}
  <ConfirmSheet
    {action}
    lines={consequences(action, game, referenceLufs)}
    onanswer={(confirmed) => answer(action, confirmed)}
  />
{/if}

<style>
  .actions {
    display: grid;
    gap: var(--space-2);
  }
</style>
