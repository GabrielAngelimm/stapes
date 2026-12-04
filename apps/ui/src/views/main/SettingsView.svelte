<!--
  Ajustes: o que acontece com jogos novos e o sistema. "Seu volume" tem a própria seção.
  Toda mudança vale na hora, inclusive para o jogo que está tocando: não existe "Salvar".
-->
<script lang="ts">
  import { FIRST_OPENING, firstOpening } from "../../lib/levels";
  import type { Settings, ToEngine } from "../../lib/protocol";
  import { readTheme, saveTheme, type Theme } from "../../lib/theme";

  interface Props {
    settings: Settings;
    engineVersion: string | null;
    send: (message: ToEngine) => void;
  }
  let { settings, engineVersion, send }: Props = $props();

  const opening = $derived(firstOpening(settings.blindShieldDb));

  let theme = $state<Theme>(readTheme());

  const THEMES: { id: Theme; label: string }[] = [
    { id: "system", label: "Sistema" },
    { id: "dark", label: "Noite" },
    { id: "light", label: "Dia" },
  ];
</script>

<main class="settings st-scroll st-rise">
  <h1 class="title">Ajustes</h1>

  <div class="cols">
    <section class="group" aria-labelledby="g-new">
      <h2 class="heading" id="g-new">Jogos novos</h2>
      <div class="rows">
        <div class="srow">
          <span class="txt">
            <span id="s-shield">Proteção na primeira vez</span>
            <span class="caption muted">Até ser medido, o jogo toca com {opening.share}</span>
          </span>
          <div class="st-seg" role="group" aria-labelledby="s-shield">
            {#each FIRST_OPENING as option (option.db)}
              <button
                type="button"
                aria-pressed={option === opening}
                onclick={() => send({ type: "setBlindShield", db: option.db })}>{option.label}</button
              >
            {/each}
          </div>
        </div>
        <div class="srow">
          <span class="txt">
            <span id="s-notice">Aviso quando um jogo abrir</span>
            <span class="caption muted">Nunca por cima de jogo em tela cheia</span>
          </span>
          <button
            class="st-toggle"
            type="button"
            role="switch"
            aria-checked={settings.launchNotice}
            aria-labelledby="s-notice"
            onclick={() => send({ type: "setLaunchNotice", enabled: !settings.launchNotice })}
          ></button>
        </div>
      </div>
    </section>

    <section class="group" aria-labelledby="g-sys">
      <h2 class="heading" id="g-sys">Sistema</h2>
      <div class="rows">
        <div class="srow">
          <span id="s-start">Iniciar com o Windows</span>
          <button
            class="st-toggle"
            type="button"
            role="switch"
            aria-checked={settings.startWithWindows}
            aria-labelledby="s-start"
            onclick={() => send({ type: "setStartWithWindows", enabled: !settings.startWithWindows })}
          ></button>
        </div>
        <div class="srow">
          <span id="s-theme">Tema</span>
          <div class="st-seg" role="group" aria-labelledby="s-theme">
            {#each THEMES as option (option.id)}
              <button
                type="button"
                aria-pressed={theme === option.id}
                onclick={() => {
                  theme = option.id;
                  saveTheme(option.id);
                }}>{option.label}</button
              >
            {/each}
          </div>
        </div>
      </div>
    </section>
  </div>

  <p class="caption muted about">Stapes {engineVersion ?? ""}. Nunca injeta código nem lê a memória dos jogos.</p>
</main>

<style>
  .settings {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: var(--space-6) calc(var(--page) - var(--scrollbar)) var(--space-6) var(--page);
    gap: var(--space-6);
  }
  h1,
  h2 {
    margin: 0;
  }
  .cols {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: var(--space-8);
    align-items: start;
  }
  .group {
    display: grid;
    gap: var(--space-3);
  }
  .txt {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .rows {
    display: grid;
  }
  .srow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    min-height: 46px;
    padding: var(--space-2) 0;
    border-top: 1px solid var(--line);
  }
  .srow:last-child {
    border-bottom: 1px solid var(--line);
  }
  .srow .st-seg {
    flex: none;
  }
  .st-toggle:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .about {
    margin: 0;
  }
</style>
