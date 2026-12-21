<!--
  A janela principal: barra de título própria e, embaixo dela, as seções. Na primeira vez que abre, a
  apresentação vem antes. Existe só enquanto está aberta: fechar libera a memória.
-->
<script lang="ts">
  import TitleBar from "../lib/components/TitleBar.svelte";
  import type { EngineLink } from "../lib/engine";
  import { WELCOME, recall, remember } from "../lib/memory";
  import { moveTo } from "../lib/motion";
  import { onMinimized, onPlaceAsked, showWindow, type Place } from "../lib/native";
  import type { Snapshot, ToEngine } from "../lib/protocol";
  import { EngineState } from "../lib/state.svelte";
  import Waiting from "../views/Waiting.svelte";
  import Workspace from "../views/main/Workspace.svelte";
  import Welcome from "../views/welcome/Welcome.svelte";

  let { engine }: { engine: EngineLink } = $props();

  /** A apresentação está na tela. */
  let presenting = $state(false);
  let greeted = false;
  /** Na primeira vez que o Stapes abre, ele se apresenta. Quem já escolheu o volume não precisa disso. */
  function greet({ settings }: Snapshot) {
    if (greeted) return;
    greeted = true;
    if (settings.referenceChosen || recall(WELCOME)) return;
    remember(WELCOME, "seen");
    presenting = true;
  }

  // svelte-ignore state_referenced_locally
  const stapes = new EngineState(engine, { snapshot: greet });
  $effect(() => engine.watch("library", true));

  let minimized = $state(false);
  $effect(() => onMinimized((value) => (minimized = value)));
  $effect(() => stapes.watchSound(!minimized));

  // A janela nasce escondida e só aparece com o que mostrar, sem piscar vazia.
  const ready = $derived(stapes.games !== null || stapes.outdated || stapes.late);
  $effect(() => {
    if (ready) showWindow();
  });

  function send(message: ToEngine) {
    // A lista muda no clique: a que o motor manda em seguida só confirma.
    if (message.type === "notAGame" || message.type === "isAGame") {
      const isGame = message.type === "isAGame";
      stapes.games = stapes.games?.map((each) => (each.game === message.game ? { ...each, isGame } : each)) ?? null;
    }
    engine.send(message);
  }

  let view = $state<Welcome | Workspace>();

  /** Aonde o painel pediu que a janela vá, até a tela dela chegar. A apresentação não se interrompe por isso. */
  let asked = $state.raw<{ place: Place; opening: boolean } | null>(null);
  $effect(() => onPlaceAsked((place, opening) => (asked = { place, opening })));
  $effect(() => {
    if (!asked || !view) return;
    if ("visit" in view) view.visit(asked.place, asked.opening);
    asked = null;
  });

  /** Entra ou sai da apresentação. Quem usa o teclado continua na tela que chegou. */
  async function present(wanted: boolean) {
    await moveTo(["dissolve"], () => (presenting = wanted));
    view?.focus();
  }
</script>

<div class="win">
  <TitleBar />
  {#if !stapes.snapshot || !stapes.games}
    {#if ready}<div class="center"><Waiting outdated={stapes.outdated} /></div>{/if}
  {:else if presenting}
    <Welcome
      games={stapes.games}
      settings={stapes.snapshot.settings}
      referenceLufs={stapes.snapshot.referenceLufs}
      {send}
      onend={() => void present(false)}
      bind:this={view}
    />
  {:else}
    <Workspace
      snapshot={stapes.snapshot}
      games={stapes.games}
      meter={stapes.meter}
      version={stapes.version}
      {send}
      onpresent={() => void present(true)}
      bind:this={view}
    />
  {/if}
</div>

<style>
  .win {
    /* A margem das seções: a mesma em todas, para o título não pular ao trocar. */
    --page: clamp(var(--space-6), 3vw, var(--space-8));
    /* Numa tela muito larga, as linhas não ficam compridas demais para os olhos. */
    --page-max: 1720px;
    width: 100vw;
    height: 100vh;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    background: var(--ground);
    color: var(--ink);
    overflow: hidden;
  }
  .center {
    display: grid;
    place-content: center;
  }
</style>
