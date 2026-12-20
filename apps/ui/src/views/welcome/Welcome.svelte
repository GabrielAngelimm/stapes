<!--
  A apresentação, na primeira vez que a janela abre. Nada nela é desenho: o medidor, o controle, as teclas e
  o painel são os do app, os jogos são os do jogador, e o que ele escolhe já fica valendo. O mesmo medidor
  conta tudo: um jogo alto que passa da linha, a linha que o jogador leva até o volume dele, um jogo novo que
  abre mais baixo e, no fim, o voo até o painel ao lado do relógio, onde ele vai encontrá-lo todo dia.
-->
<script lang="ts">
  import Icon from "../../lib/components/Icon.svelte";
  import StrengthKeys from "../../lib/components/StrengthKeys.svelte";
  import type { Sound } from "../../lib/levels";
  import { moveTo, type Change } from "../../lib/motion";
  import { Optimistic } from "../../lib/optimistic.svelte";
  import type { LibraryGame, Settings, ToEngine } from "../../lib/protocol";
  import { ScenePlayer } from "../../lib/scene.svelte";
  import { YourVolume } from "../../lib/tuning.svelte";
  import { pickCast } from "./cast";
  import Screen from "./Screen.svelte";
  import Wall from "./Wall.svelte";

  interface Props {
    games: LibraryGame[];
    settings: Settings;
    referenceLufs: number;
    send: (message: ToEngine) => void;
    /** Terminou, ou o jogador pulou. */
    onend: () => void;
  }
  let { games, settings, referenceLufs, send, onend }: Props = $props();

  // Os jogos não mudam no meio da história, mesmo que a biblioteca mude.
  // svelte-ignore state_referenced_locally
  const cast = pickCast(games, referenceLufs);

  const STEPS = ["loud", "volume", "first", "tray"] as const;
  type Step = (typeof STEPS)[number];
  let step = $state<Step>("loud");
  const at = $derived(STEPS.indexOf(step));
  /** O primeiro jogo só abre uma vez: voltar ao começo não repete a chegada dele. */
  let arriving = $state(true);

  const yours = new YourVolume(
    () => referenceLufs,
    (message) => send(message),
  );
  const shield = new Optimistic(() => settings.blindShieldDb);

  const scene = new ScenePlayer();
  let sound = $state.raw<Sound | null>(null);
  $effect(() => () => scene.stop());
  $effect(() => scene.follow(yours.lufs));
  // Enquanto a cena toca, as luzes mostram o som dela a cada quadro.
  $effect(() => {
    if (!scene.playing) return;
    const listen = () => {
      sound = scene.sound();
      frame = requestAnimationFrame(listen);
    };
    let frame = requestAnimationFrame(listen);
    return () => {
      cancelAnimationFrame(frame);
      sound = null;
    };
  });

  let forwardKey = $state<HTMLElement>();
  /** A tecla que segue adiante recebe o foco. */
  export const focus = () => forwardKey?.focus();

  function go(to: Step) {
    if (step === "volume") scene.stop();
    const way = STEPS.indexOf(to) > at ? "next" : "back";
    const changes: Change[] = to === "tray" || step === "tray" ? [way, "dock"] : [way];
    void moveTo(changes, () => {
      arriving = false;
      step = to;
    });
  }

  function next() {
    if (step === "volume") yours.choose(yours.level);
    const to = STEPS[at + 1];
    if (to) go(to);
    else onend();
  }
  function back() {
    const to = STEPS[at - 1];
    if (!to) return;
    // No começo, "Voltar" some, e o foco não pode sumir com ela.
    if (at === 1) focus();
    go(to);
  }
  /** Um clique duplo anda um passo só. */
  const once = (walk: () => void) => (event: MouseEvent) => {
    if (event.detail < 2) walk();
  };

  const forward = $derived(
    { loud: "Continuar", volume: `Usar ${yours.level}`, first: "Continuar", tray: "Ver meus jogos" }[step],
  );
</script>

<main class="welcome st-fade" class:docked={step === "tray"}>
  <div class="words" aria-live="polite">
    {#if step === "loud"}
      <h1 id="welcome-title">O Stapes baixa os jogos altos demais</h1>
      <p>Ele faz isso sozinho, antes do primeiro som. O amarelo é o que ele tira. Um jogo que já toca baixo fica como está.</p>
      {#if cast.loud && cast.isExample}
        <p class="caption tip">Aqui, {cast.loud.title} é só um exemplo. O Stapes mede cada jogo quando você abre.</p>
      {/if}
    {:else if step === "volume"}
      <h1 id="welcome-title">Escolha o seu volume</h1>
      <p>É o mais alto que um jogo pode tocar. Arraste a linha amarela até ficar confortável para você.</p>
      <div class="listen">
        <button class="st-btn" type="button" onclick={() => (scene.playing ? scene.stop() : void scene.play(yours.lufs))}>
          {#if scene.playing}<Icon name="stop" />Parar{:else}<Icon name="play" />Ouvir uma cena{/if}
        </button>
        <span class="caption muted st-lines"><span>Passos, música e uma explosão.</span><span>Começa baixinho.</span></span>
      </div>
    {:else if step === "first"}
      <h1 id="welcome-title">Um jogo novo abre mais baixo</h1>
      <p>O Stapes ainda não sabe o volume dele. Com uns 20 segundos de som, mede o jogo e leva até o seu volume.</p>
      <StrengthKeys
        blindShieldDb={shield.current}
        labelledby="welcome-title"
        onchoose={(db) => {
          shield.choose(db);
          send({ type: "setBlindShield", db });
        }}
      />
    {:else}
      <h1 id="welcome-title">O Stapes fica ao lado do relógio</h1>
      <p>Ele abre com o Windows e trabalha mesmo com esta janela fechada.</p>
      <p>Clique no ícone para mudar o volume do jogo aberto. Experimente ao lado, nada muda de verdade.</p>
      <p class="caption tip">Não achou o ícone? O Windows guarda os novos na setinha. Abra e arraste o do Stapes para a barra.</p>
    {/if}
  </div>

  <Screen
    {cast}
    isNew={step === "first"}
    opening={step === "first" ? shield.current : 0}
    tray={step === "tray"}
    referenceLufs={yours.lufs}
    onopen={onend}
  />

  {#if step !== "tray"}
    <div class="stage">
      <Wall
        story={step}
        loudnessLufs={cast.loudnessLufs}
        {yours}
        blindShieldDb={shield.current}
        {sound}
        {arriving}
      />
    </div>
  {/if}

  <footer>
    <div class="steps" role="img" aria-label="Passo {at + 1} de {STEPS.length}">
      {#each STEPS as each, index (each)}<i class:on={index <= at}></i>{/each}
    </div>
    <button class="st-link caption skip" class:gone={step === "tray"} type="button" onclick={onend}>Pular</button>
    <button class="st-btn back" class:gone={at === 0} type="button" onclick={once(back)}>Voltar</button>
    <button class="st-btn st-btn--primary forward" type="button" onclick={once(next)} bind:this={forwardKey}>
      {forward}
    </button>
  </footer>
</main>

<style>
  .welcome {
    --page: clamp(32px, 4.6vw, 56px);
    display: grid;
    grid-template:
      "words screen" minmax(0, 1fr)
      "stage stage" auto
      "keys keys" auto / minmax(0, 1fr) minmax(0, 1.1fr);
    gap: var(--space-6) var(--space-12);
    width: 100%;
    max-width: 1240px;
    height: 100%;
    max-height: 840px;
    margin: auto;
    padding: 40px var(--page) 28px;
  }
  .docked {
    grid-template-areas: "words screen" "words screen" "keys keys";
  }
  .words {
    grid-area: words;
    display: grid;
    align-content: start;
    gap: var(--space-3);
    min-width: 0;
  }
  h1 {
    margin: 0 0 var(--space-1);
    font: 640 clamp(30px, 4vw, 48px) / 1.08 var(--font-display);
    font-stretch: 112%;
    letter-spacing: -0.025em;
    text-wrap: balance;
  }
  .words p {
    max-width: 46ch;
    color: var(--ink-muted);
    font: 400 15px/23px var(--font-sans);
    text-wrap: pretty;
  }
  .words .tip {
    margin-top: var(--space-2);
    padding-top: var(--space-4);
    border-top: 1px solid var(--line);
    font: 400 13px/19px var(--font-sans);
  }
  .listen {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    margin-top: var(--space-2);
  }
  .welcome :global(.screen) {
    grid-area: screen;
  }
  .stage {
    grid-area: stage;
  }
  footer {
    grid-area: keys;
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .steps {
    display: flex;
    gap: 3px;
    margin-right: var(--space-3);
  }
  .steps i {
    width: 22px;
    height: 4px;
    border-radius: 1px;
    background: var(--meter-off);
    transition: background-color 0.3s;
  }
  .steps i.on {
    background: var(--ink);
  }
  .skip {
    margin-right: auto;
  }
  .gone {
    visibility: hidden;
  }
  .forward {
    min-width: 150px;
  }
  footer .st-btn {
    height: 40px;
    font-size: 14px;
  }
  @media (height < 680px) {
    .welcome {
      row-gap: var(--space-4);
      padding-block: 28px 20px;
    }
    .words {
      gap: var(--space-2);
    }
    h1 {
      font-size: 30px;
    }
    .words p {
      font: 400 14px/20px var(--font-sans);
    }
  }
</style>
