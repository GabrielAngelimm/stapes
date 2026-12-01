<!--
  Ajustes: os dois modos, a referência, o que acontece com jogos novos e o sistema.
  Toda mudança vale na hora, inclusive para o jogo que está tocando: não existe "Salvar".
-->
<script lang="ts">
  import Icon from "../../lib/components/Icon.svelte";
  import Slider from "../../lib/components/Slider.svelte";
  import { formatGain, formatLufs } from "../../lib/format";
  import type { ModeView, Settings, ToEngine } from "../../lib/protocol";
  import { readTheme, saveTheme, type Theme } from "../../lib/theme";

  interface Props {
    settings: Settings;
    referenceLufs: number;
    engineVersion: string | null;
    send: (message: ToEngine) => void;
  }
  let { settings, referenceLufs, engineVersion, send }: Props = $props();

  const REFERENCE_MIN = -30;
  const REFERENCE_MAX = -12;
  const SHIELD_STEP = 1;
  const SHIELD_MIN = -24;
  const SHIELD_MAX = -6;

  /** O valor enquanto o jogador arrasta; o motor só recebe quando ele solta. */
  let dragging = $state<number | null>(null);
  const reference = $derived(dragging ?? referenceLufs);

  let theme = $state<Theme>(readTheme());

  const margin = $derived(
    new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 1 }).format(settings.jumpScareMarginDb),
  );

  const MODES: { id: ModeView; name: string; note?: string; text: (margin: string) => string }[] = [
    {
      id: "againstJumpScares",
      name: "Contra susto",
      note: "padrão",
      text: (m) =>
        `Baixa só os jogos que abrem bem acima da sua referência, até ${m} dB acima dela. Um jogo que você já ajustou fica como está.`,
    },
    {
      id: "levelAll",
      name: "Nivelar todos",
      text: () => "Deixa todos os jogos na sua referência, mesmo os que passam só um pouco dela.",
    },
  ];

  const THEMES: { id: Theme; label: string }[] = [
    { id: "system", label: "Sistema" },
    { id: "dark", label: "Noite" },
    { id: "light", label: "Dia" },
  ];

  const shield = (direction: 1 | -1) => {
    const next = Math.min(SHIELD_MAX, Math.max(SHIELD_MIN, settings.blindShieldDb + direction * SHIELD_STEP));
    if (next !== settings.blindShieldDb) send({ type: "setBlindShield", db: next });
  };

  const spoken = (lufs: number) => `${lufs < 0 ? "menos " : ""}${Math.abs(Math.round(lufs))} LUFS`;
</script>

<main class="settings">
  <h1 class="title">Ajustes</h1>

  <div class="cols">
    <div class="col">
      <section class="group" aria-labelledby="g-prot">
        <h2 class="heading" id="g-prot">Proteção</h2>
        <div class="modes" role="radiogroup" aria-labelledby="g-prot">
          {#each MODES as mode (mode.id)}
            <label class="mode" data-on={settings.mode === mode.id}>
              <input
                type="radio"
                name="mode"
                checked={settings.mode === mode.id}
                onchange={() => send({ type: "setMode", mode: mode.id })}
              />
              <span class="txt">
                <span class="name">{mode.name}{#if mode.note}<span class="caption muted note">{mode.note}</span>{/if}</span>
                <span class="caption muted">{mode.text(margin)}</span>
              </span>
            </label>
          {/each}
        </div>
        <p class="rule caption">O Stapes só abaixa. Nunca passa do volume que o jogo tinha no mixer do Windows.</p>
      </section>

      <section class="group" aria-labelledby="g-ref">
        <h2 class="heading" id="g-ref">Referência</h2>
        <div class="refbox">
          <div class="top">
            <span class="caption muted" id="ref-label">O volume que é confortável para você</span>
            <span class="readout">{formatLufs(reference)}</span>
          </div>
          <Slider
            value={reference}
            min={REFERENCE_MIN}
            max={REFERENCE_MAX}
            labelledby="ref-label"
            valuetext={spoken}
            oninput={(lufs) => (dragging = lufs)}
            oncommit={(lufs) => {
              dragging = null;
              if (lufs !== referenceLufs) send({ type: "setReference", lufs });
            }}
          />
          <div class="st-scale readout-sm scale"><span>{"−"}30 baixo</span><span>{"−"}12 alto</span></div>
        </div>
      </section>
    </div>

    <div class="col">
      <section class="group" aria-labelledby="g-new">
        <h2 class="heading" id="g-new">Jogos novos</h2>
        <div class="rows">
          <div class="srow">
            <span class="txt"><span id="s-shield">Volume na primeira abertura</span><span class="caption muted">Até o Stapes medir o jogo</span></span>
            <div class="st-step" role="group" aria-labelledby="s-shield">
              <button type="button" aria-label="Mais baixo, 1 dB" disabled={settings.blindShieldDb <= SHIELD_MIN} onclick={() => shield(-1)}><Icon name="minus" /></button>
              <output aria-live="polite">{formatGain(settings.blindShieldDb)}</output>
              <button type="button" aria-label="Mais alto, 1 dB" disabled={settings.blindShieldDb >= SHIELD_MAX} onclick={() => shield(1)}><Icon name="plus" /></button>
            </div>
          </div>
          <div class="srow">
            <span class="txt"><span id="s-notice">Aviso quando um jogo abrir</span><span class="caption muted">Nunca por cima de jogo em tela cheia</span></span>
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

      <p class="caption muted about">
        Stapes {engineVersion ?? ""} · nunca injeta código nem lê a memória dos jogos
      </p>
    </div>
  </div>
</main>

<style>
  .settings {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: var(--space-6) var(--space-8) var(--space-6);
    gap: var(--space-6);
    overflow-y: auto;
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
  .col {
    display: grid;
    gap: var(--space-6);
  }
  .group {
    display: grid;
    gap: var(--space-3);
  }
  .modes {
    display: grid;
    gap: var(--space-2);
  }
  .mode {
    display: grid;
    grid-template-columns: 18px minmax(0, 1fr);
    gap: var(--space-3);
    align-items: start;
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-md);
    background: var(--surface);
    box-shadow: inset 0 0 0 1px var(--line);
    cursor: pointer;
  }
  .mode[data-on="true"] {
    background: var(--surface-raised);
    box-shadow: inset 0 0 0 1px var(--line-strong);
  }
  .mode:has(input:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .mode input {
    appearance: none;
    margin: 1px 0 0;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 1.5px solid var(--line-strong);
    display: grid;
    place-items: center;
    outline: none;
  }
  .mode input:checked {
    border-color: var(--muff);
  }
  .mode input:checked::after {
    content: "";
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--muff);
  }
  .txt {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .name {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    font-weight: 600;
  }
  .note {
    font-weight: 400;
  }
  .rule {
    margin: 0;
    color: var(--ink-muted);
  }
  .refbox {
    display: grid;
    gap: var(--space-2);
    padding: var(--space-4);
    background: var(--surface);
    border-radius: var(--radius-md);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .scale {
    margin-top: 0;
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
  .srow .txt {
    gap: 2px;
  }
  .srow :global(.st-step) {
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
