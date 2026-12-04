<!--
  O tema: o símbolo do Stapes em três luzes, da noite para o dia. A escolhida se abre e acende o
  abafador.
-->
<script lang="ts">
  import { readTheme, saveTheme, type Theme } from "../theme";
  import Mark from "./Mark.svelte";

  const THEMES: { id: Theme; label: string; lights: ("dark" | "light")[] }[] = [
    { id: "dark", label: "Noite", lights: ["dark"] },
    { id: "system", label: "Do Windows", lights: ["dark", "light"] },
    { id: "light", label: "Dia", lights: ["light"] },
  ];

  let theme = $state<Theme>(readTheme());

  function choose(next: Theme) {
    theme = next;
    saveTheme(next);
  }
</script>

<div class="lights" role="radiogroup" aria-label="Tema">
  {#each THEMES as option (option.id)}
    <label>
      <input class="st-radio" type="radio" name="theme" checked={option.id === theme} onchange={() => choose(option.id)} />
      <span class="picture" aria-hidden="true">
        {#each option.lights as light (light)}
          <span class="light" data-theme={light}><Mark size={32} plate={option.id === theme ? "muff" : "ink"} /></span>
        {/each}
      </span>
      <span class="caption">{option.label}</span>
    </label>
  {/each}
</div>

<style>
  .lights {
    display: flex;
  }
  label {
    position: relative;
    display: grid;
    flex: 1 1 72px;
    gap: var(--space-2);
    min-width: 0;
    color: var(--ink-muted);
    text-align: center;
    transition:
      flex-grow 0.28s cubic-bezier(0.2, 0.8, 0.2, 1),
      color 0.12s;
  }
  label:hover {
    color: var(--ink);
  }
  label:has(input:checked) {
    flex-grow: 2.2;
    color: var(--ink);
  }
  label:has(input:checked) .caption {
    font-weight: 600;
  }

  .picture {
    display: grid;
    height: 64px;
    overflow: hidden;
  }
  /* Sem isto, um fio do fundo aparece entre duas luzes que caem no meio de um pixel. */
  label + label .picture {
    margin-left: -1px;
  }
  label:first-child .picture {
    border-radius: var(--radius-md) 0 0 var(--radius-md);
  }
  label:last-child .picture {
    border-radius: 0 var(--radius-md) var(--radius-md) 0;
  }
  /* O anel do foco passa por cima das luzes vizinhas. */
  label:has(input:focus-visible) {
    z-index: 1;
  }
  label:has(input:focus-visible) .picture {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .light {
    grid-area: 1 / 1;
    display: grid;
    place-items: center;
    background: var(--ground);
  }
  /* "Do Windows" é um ou o outro: a luz corta o símbolo no meio. */
  .light + .light {
    clip-path: polygon(calc(50% + 16px) 0, 100% 0, 100% 100%, calc(50% - 16px) 100%);
  }
</style>
