<!--
  A janela principal: barra de título própria e, embaixo dela, as seções. Na primeira vez que abre, a
  apresentação vem antes. Existe só enquanto está aberta: fechar libera a memória.
-->
<script lang="ts">
  import TitleBar from "../lib/components/TitleBar.svelte";
  import type { EngineLink } from "../lib/engine";
  import { WELCOME, recall, remember } from "../lib/memory";
  import { moveTo } from "../lib/motion";
  import type { GameKey, LibraryGame, MeterFrame, Snapshot, ToEngine } from "../lib/protocol";
  import Workspace from "./main/Workspace.svelte";
  import Welcome from "./welcome/Welcome.svelte";

  let { engine, onready }: { engine: EngineLink; onready?: () => void } = $props();

  // O motor sempre manda tudo de novo, e nada aqui muda por dentro.
  let snapshot = $state.raw<Snapshot | null>(null);
  /** `null` até o motor responder. */
  let games = $state.raw<LibraryGame[] | null>(null);
  let meter = $state.raw<MeterFrame | null>(null);
  let engineVersion = $state<string | null>(null);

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

  $effect(() => {
    const disconnect = engine.connect({
      snapshot: (next) => {
        greet(next);
        snapshot = next;
      },
      hello: (version) => (engineVersion = version),
      meter: (frame) => (meter = frame),
      library: (library) => {
        games = library.games;
        onready?.();
      },
    });
    engine.watch("library", true);
    engine.watch("meters", true);
    return disconnect;
  });

  const send = (message: ToEngine) => engine.send(message);

  /** A lista muda no clique: a que o motor manda em seguida só confirma. */
  function setIsGame(game: GameKey, isGame: boolean) {
    games = games?.map((each) => (each.game === game ? { ...each, isGame } : each)) ?? null;
    send({ type: isGame ? "isAGame" : "notAGame", game });
  }

  const present = (wanted: boolean) => moveTo(["theme"], () => (presenting = wanted));
</script>

<div class="win">
  <TitleBar />
  {#if !presenting}
    <Workspace
      {snapshot}
      games={games ?? []}
      {meter}
      {engineVersion}
      {send}
      onisgame={setIsGame}
      onpresent={() => present(true)}
    />
  {:else if snapshot && games}
    <!-- Ela mostra os jogos do próprio jogador: só começa quando eles chegam. -->
    <Welcome {games} settings={snapshot.settings} referenceLufs={snapshot.referenceLufs} {send} onend={() => present(false)} />
  {/if}
</div>

<style>
  .win {
    /* A margem das seções: a mesma em todas, para o título não pular ao trocar. */
    --page: clamp(var(--space-6), 3vw, var(--space-8));
    width: 100vw;
    height: 100vh;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    background: var(--ground);
    color: var(--ink);
    overflow: hidden;
  }
</style>
