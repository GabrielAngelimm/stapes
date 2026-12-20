<!-- O tema, escolhido pela cara dele: uma miniatura da janela em cada um. -->
<script lang="ts">
  import { readTheme, saveTheme, type Theme } from "../theme";

  const THEMES: { id: Theme; label: string; shows: ("dark" | "light")[] }[] = [
    { id: "system", label: "Do Windows", shows: ["dark", "light"] },
    { id: "dark", label: "Noite", shows: ["dark"] },
    { id: "light", label: "Dia", shows: ["light"] },
  ];

  let theme = $state<Theme>(readTheme());

  function choose(next: Theme, input: Element) {
    theme = next;
    saveTheme(next, input.closest(".st-choice") ?? input);
  }
</script>

<div class="options" role="radiogroup" aria-label="Tema">
  {#each THEMES as option (option.id)}
    <label class="st-choice">
      <input type="radio" name="theme" checked={option.id === theme} onchange={(event) => choose(option.id, event.currentTarget)} />
      <span class="picture" aria-hidden="true">
        {#each option.shows as shown (shown)}
          <span class="window" data-theme={shown}>
            <span class="side"><i></i><i></i></span>
            <span class="page"><i class="card"></i><i></i><i></i></span>
          </span>
        {/each}
      </span>
      <span class="caption">{option.label}</span>
    </label>
  {/each}
</div>

<style>
  .options {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-3);
  }
  .st-choice {
    gap: var(--space-2);
    padding: var(--space-2);
    justify-items: center;
  }
  .picture {
    position: relative;
    display: grid;
    width: 100%;
    height: 62px;
    border-radius: var(--radius-sm);
    box-shadow: 0 0 0 1px var(--line);
    overflow: hidden;
  }
  .window {
    grid-area: 1 / 1;
    display: grid;
    grid-template-columns: 26% 1fr;
    background: var(--ground);
  }
  /* "Do Windows" mostra os dois, cortados na mesma diagonal. */
  .window:not(:last-child) {
    clip-path: polygon(0 0, 63% 0, 39% 100%, 0 100%);
  }
  .window + .window {
    clip-path: polygon(62% 0, 100% 0, 100% 100%, 38% 100%);
  }
  .side,
  .page {
    display: grid;
    align-content: start;
    gap: 5px;
    padding: 8px 6px;
  }
  .side {
    background: var(--surface);
  }
  .window i {
    height: 3px;
    border-radius: 1px;
    background: var(--line-strong);
    opacity: 0.5;
  }
  .window .side i:first-child {
    background: var(--ink);
    opacity: 1;
  }
  .window .card {
    height: 16px;
    border-radius: var(--radius-xs);
    background: linear-gradient(90deg, var(--ink) 0 46%, var(--muff) 46% 70%, transparent 70%) 5px 6px / calc(100% - 10px) 4px no-repeat var(--surface-raised);
    opacity: 1;
  }
</style>
