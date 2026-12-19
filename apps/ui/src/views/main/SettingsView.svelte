<!--
  Ajustes: a proteção na primeira vez, o sistema e o tema. "Seu volume" tem a própria seção.
  Toda mudança vale na hora: não existe "Salvar".
-->
<script lang="ts">
  import FirstOpening from "../../lib/components/FirstOpening.svelte";
  import ThemePicker from "../../lib/components/ThemePicker.svelte";
  import type { Settings, ToEngine } from "../../lib/protocol";

  interface Props {
    settings: Settings;
    engineVersion: string | null;
    send: (message: ToEngine) => void;
  }
  let { settings, engineVersion, send }: Props = $props();
</script>

<main class="st-page st-scroll">
  <div class="st-head">
    <h1 class="title">Ajustes</h1>
    <p class="caption muted">Toda mudança vale na hora.</p>
  </div>

  <div class="groups">
    <section class="st-panel wide" aria-labelledby="g-first">
      <FirstOpening blindShieldDb={settings.blindShieldDb} onchange={(db) => send({ type: "setBlindShield", db })} />
    </section>

    <section class="st-panel" aria-labelledby="g-system">
      <h2 class="heading" id="g-system">Sistema</h2>
      <div class="switch">
        <span class="text">
          <span id="s-start">Iniciar com o Windows</span>
          <span class="caption muted">Para proteger desde o primeiro jogo.</span>
        </span>
        <button
          class="st-toggle"
          type="button"
          role="switch"
          aria-checked={settings.startWithWindows}
          aria-labelledby="s-start"
          onclick={() => send({ type: "setStartWithWindows", enabled: !settings.startWithWindows })}
        ></button>
      </div>
      <div class="switch">
        <span class="text">
          <span id="s-notice">Avisar quando um jogo abrir</span>
          <span class="caption muted">Nunca por cima de um jogo em tela cheia.</span>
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
    </section>

    <section class="st-panel" aria-labelledby="g-theme">
      <h2 class="heading" id="g-theme">Tema</h2>
      <ThemePicker />
    </section>
  </div>

  <footer class="caption muted">
    <span>O Stapes só usa o mixer de volume do Windows. Nunca injeta código nem lê a memória dos jogos.</span>
    <span>Versão {engineVersion ?? ""}</span>
  </footer>
</main>

<style>
  .groups {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-4);
  }
  .wide {
    grid-column: 1 / -1;
  }
  .switch {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-6);
  }
  .text {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  footer {
    display: flex;
    justify-content: space-between;
    gap: var(--space-6);
  }
</style>
