<!--
  O que dá para fazer com um jogo: nunca baixá-lo e medi-lo de novo. Duas teclas iguais, e as duas
  perguntam antes, dizendo o que muda. Voltar a proteger não pergunta: é o lado seguro.
  A pergunta sobe no elemento posicionado que estiver em volta.
-->
<script lang="ts">
  import { tick } from "svelte";

  import { describeNeverLowering, describeRemeasuring } from "../format";
  import ConfirmSheet from "./ConfirmSheet.svelte";
  import Icon from "./Icon.svelte";

  interface Props {
    loudnessLufs: number | null;
    adjustmentDb: number;
    referenceLufs: number;
    ignored: boolean;
    /** O jogo está aberto agora, então o que muda vale na hora. */
    playing: boolean;
    onignore: (ignored: boolean) => void;
    /** Só onde há lugar para as duas: no painel da bandeja, fica a que se usa jogando. */
    onremeasure?: () => void;
    /** Há uma medição para refazer. */
    canRemeasure?: boolean;
  }
  let {
    loudnessLufs,
    adjustmentDb,
    referenceLufs,
    ignored,
    playing,
    onignore,
    onremeasure,
    canRemeasure = false,
  }: Props = $props();

  let asking = $state<"never" | "remeasure" | null>(null);
  let pressed: HTMLElement | null = null;

  const never = $derived(describeNeverLowering({ loudnessLufs, adjustmentDb }, referenceLufs, playing));
  const key = $derived(onremeasure ? "st-pad" : "st-btn");

  function ask(event: MouseEvent, question: "never" | "remeasure") {
    pressed = event.currentTarget as HTMLElement;
    asking = question;
  }
  /** Responde a pergunta e devolve o foco para a tecla que a abriu. */
  function answer(confirmed: boolean) {
    const question = asking;
    asking = null;
    if (confirmed && question === "never") onignore(true);
    if (confirmed && question === "remeasure") onremeasure?.();
    void tick().then(() => pressed?.focus());
  }
</script>

<div class="actions" inert={asking !== null}>
  {#if ignored}
    <button class={key} type="button" onclick={() => onignore(false)}><Icon name="headphones" /><span>Voltar a proteger</span></button>
  {:else}
    <button class={key} type="button" onclick={(event) => ask(event, "never")}><Icon name="speaker" /><span>Nunca baixar</span></button>
  {/if}
  {#if onremeasure}
    <button class="{key} again" type="button" disabled={!canRemeasure} onclick={(event) => ask(event, "remeasure")}>
      <Icon name="refresh" /><span>Medir de novo</span>
    </button>
  {/if}
</div>

{#if asking === "never"}
  <ConfirmSheet question="Nunca baixar este jogo?" lines={never} confirm="Nunca baixar" onanswer={answer} />
{:else if asking === "remeasure"}
  <ConfirmSheet question="Medir este jogo de novo?" lines={describeRemeasuring(playing)} confirm="Medir de novo" onanswer={answer} />
{/if}

<style>
  .actions {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    gap: var(--space-2);
  }
  .again :global(.st-ico) {
    transition:
      color 0.14s,
      transform 0.5s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .again:not(:disabled):hover :global(.st-ico) {
    transform: rotate(180deg);
  }
</style>
