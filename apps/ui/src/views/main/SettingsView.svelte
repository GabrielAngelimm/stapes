<!--
  Ajustes: a proteção na primeira vez, o sistema e o tema. "Seu volume" tem a própria seção.
  Toda mudança vale na hora: não existe "Salvar".
-->
<script lang="ts">
  import FirstOpening from "../../lib/components/FirstOpening.svelte";
  import ThemePicker from "../../lib/components/ThemePicker.svelte";
  import Toggle from "../../lib/components/Toggle.svelte";
  import { reportProblem } from "../../lib/native";
  import type { Settings, ToEngine } from "../../lib/protocol";

  interface Props {
    settings: Settings;
    referenceLufs: number;
    version: string | null;
    send: (message: ToEngine) => void;
    onpresent: () => void;
  }
  let { settings, referenceLufs, version, send, onpresent }: Props = $props();
</script>

<main class="st-page st-scroll">
  <div class="st-head">
    <h1 class="title">Ajustes</h1>
    <p class="caption muted">Toda mudança vale na hora.</p>
  </div>

  <div class="groups">
    <section class="st-panel wide" aria-labelledby="g-first">
      <FirstOpening
        titleId="g-first"
        blindShieldDb={settings.blindShieldDb}
        {referenceLufs}
        onchange={(db) => send({ type: "setBlindShield", db })}
      />
    </section>

    <section class="st-panel" aria-labelledby="g-system">
      <h2 class="heading" id="g-system">Sistema</h2>
      <Toggle
        label="Iniciar com o Windows"
        about="Para proteger desde o primeiro jogo."
        checked={settings.startWithWindows}
        onchange={(enabled) => send({ type: "setStartWithWindows", enabled })}
      />
      <Toggle
        label="Avisar quando um jogo abrir"
        about="Nunca por cima de um jogo em tela cheia."
        checked={settings.launchNotice}
        onchange={(enabled) => send({ type: "setLaunchNotice", enabled })}
      />
    </section>

    <section class="st-panel" aria-labelledby="g-theme">
      <h2 class="heading" id="g-theme">Tema</h2>
      <ThemePicker />
    </section>
  </div>

  <footer class="caption muted">
    <span class="promise">O Stapes só mexe no mixer de volume do Windows e ouve o jogo como um app de gravação. Nunca injeta código nem lê a memória dos jogos.</span>
    <span class="about">
      <button class="st-link" type="button" onclick={onpresent}>Ver a apresentação</button>
      <button class="st-link" type="button" onclick={reportProblem}>Relatar um problema</button>
      <span>Versão {version}</span>
    </span>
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
    align-content: stretch;
  }
  /* Numa janela larga, a proteção fica de um lado, e o sistema e o tema, um embaixo do outro, do outro. */
  @container page (width >= 1280px) {
    .groups {
      grid-template-columns: minmax(0, 1fr) 440px;
    }
    .wide {
      grid-area: 1 / 1 / span 2;
    }
  }
  footer,
  .about {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-6);
  }
  .about {
    flex: none;
  }
  /* Quando não cabe numa linha, quebra entre as duas frases. */
  .promise {
    text-wrap: balance;
  }
</style>
