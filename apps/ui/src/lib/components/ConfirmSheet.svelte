<!--
  Uma pergunta antes de algo que muda o som. Sobe da borda de baixo do painel em que está, escurece
  o resto e não empurra nada. Esc, clicar fora e "Cancelar" dizem a mesma coisa: deixe como está.
-->
<script lang="ts">
  import { fade, sheet } from "../motion";
  import ActionSign, { type Action } from "./ActionSign.svelte";

  interface Props {
    /** O desenho da tecla que abriu a pergunta. */
    action: Action;
    question: string;
    /** O que muda, uma frase por linha. */
    lines: readonly string[];
    /** O verbo do botão que confirma. */
    confirm: string;
    onanswer: (confirmed: boolean) => void;
  }
  let { action, question, lines, confirm, onanswer }: Props = $props();

  const id = $props.id();
  const focus = (node: HTMLElement) => node.focus();

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLElement }) {
    // Esc responde a pergunta, sem fechar o detalhe em volta dela.
    if (event.key === "Escape") {
      event.stopPropagation();
      onanswer(false);
      return;
    }
    if (event.key !== "Tab") return;
    // O foco fica na pergunta até ela ter resposta.
    const answers = [...event.currentTarget.querySelectorAll("button")];
    const next = answers[(answers.indexOf(document.activeElement as HTMLButtonElement) + 1) % answers.length];
    event.preventDefault();
    next?.focus();
  }
</script>

<div class="st-scrim" role="presentation" transition:fade onclick={() => onanswer(false)}></div>
<div
  class="st-sheet"
  role="alertdialog"
  aria-modal="true"
  aria-labelledby="{id}-question"
  aria-describedby="{id}-lines"
  tabindex="-1"
  transition:sheet
  {onkeydown}
>
  <div class="st-sheet__head">
    <ActionSign {action} />
    <p class="heading" id="{id}-question">{question}</p>
  </div>
  <p class="caption muted st-lines" id="{id}-lines">
    {#each lines as line (line)}<span>{line}</span>{/each}
  </p>
  <div class="st-sheet__answers">
    <button class="st-btn st-btn--primary" type="button" onclick={() => onanswer(true)}>{confirm}</button>
    <button class="st-btn" type="button" use:focus onclick={() => onanswer(false)}>Cancelar</button>
  </div>
</div>
