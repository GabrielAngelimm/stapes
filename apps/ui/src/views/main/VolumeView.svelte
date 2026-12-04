<!--
  "Seu volume": o mais alto que um jogo pode tocar. O controle e os jogos dividem a mesma escala,
  e a linha amarela passa por todos: o que fica depois dela é o que o Stapes tira.
  Dá para escolher ouvindo uma cena ou a partir de um jogo que já está bom.
-->
<script lang="ts">
  import Cover from "../../lib/components/Cover.svelte";
  import Icon from "../../lib/components/Icon.svelte";
  import Slider from "../../lib/components/Slider.svelte";
  import VolumeReadout from "../../lib/components/VolumeReadout.svelte";
  import {
    LEVEL_MAX,
    YOUR_VOLUME,
    canBeYourVolume,
    clampTo,
    gainFor,
    gameVolume,
    measuredGames,
    toLevel,
    toLufs,
  } from "../../lib/levels";
  import type { LibraryGame, ToEngine } from "../../lib/protocol";
  import { ScenePlayer } from "../../lib/scene.svelte";

  interface Props {
    games: LibraryGame[];
    referenceLufs: number;
    /** O jogador já escolheu, ou o Stapes ainda usa o padrão? */
    chosen: boolean;
    send: (message: ToEngine) => void;
  }
  let { games, referenceLufs, chosen, send }: Props = $props();

  /** O número enquanto o jogador arrasta; o motor só recebe quando ele solta. */
  let dragging = $state<number | null>(null);
  const level = $derived(dragging ?? clampTo(YOUR_VOLUME, Math.round(toLevel(referenceLufs))));
  const lufs = $derived(toLufs(level));

  const scene = new ScenePlayer();
  $effect(() => () => scene.stop());
  $effect(() => scene.follow(lufs));

  const choose = (reference: number) => send({ type: "setReference", lufs: reference });

  const rows = $derived(
    measuredGames(games).map((game) => ({
      ...game,
      gainDb: game.ignored ? 0 : gainFor(game.loudnessLufs, game.adjustmentDb, lufs),
    })),
  );
</script>

<main class="page st-scroll st-rise">
  <div class="head">
    <h1 class="title">Seu volume</h1>
    <p class="caption muted">Um jogo mais alto que isso é baixado até aqui. Um mais baixo fica como está.</p>
  </div>

  <section class="board" style:--level={level / LEVEL_MAX} aria-label="Escolher o seu volume">
    <div class="line" aria-hidden="true"><i></i></div>

    <div class="row control">
      <div class="picked">
        <output class="big" id="your-volume">{level}</output>
        {#if !chosen}
          <button class="st-btn st-btn--primary" type="button" onclick={() => choose(lufs)}>Usar {level}</button>
        {/if}
      </div>
      <div class="scale">
        <Slider
          value={level}
          range={YOUR_VOLUME}
          scale={{ min: 0, max: LEVEL_MAX }}
          labelledby="your-volume"
          valuetext={(value) => `Seu volume ${value}`}
          oninput={(value) => (dragging = value)}
          oncommit={(value) => {
            dragging = null;
            choose(toLufs(value));
          }}
        />
        <div class="ends caption muted" aria-hidden="true"><span>0</span><span>{LEVEL_MAX}</span></div>
      </div>
      <div class="buttons">
        <button class="st-btn" type="button" onclick={() => (scene.playing ? scene.stop() : void scene.play(lufs))}>
          {#if scene.playing}<Icon name="stop" />Parar{:else}<Icon name="play" />Ouvir uma cena{/if}
        </button>
        <p class="caption muted">{scene.playing ? "Arraste até ficar confortável." : "Passos, música e uma explosão ao longe. Começa baixinho."}</p>
      </div>
    </div>

    {#each rows as game (game.game)}
      {@const volume = gameVolume(game)}
      {#if volume}
        <div class="row game">
          <div class="who">
            <Cover game={game.game} title={game.title} art={game.art} />
            <span class="st-row__name">{game.title}</span>
          </div>
          <div class="bar" aria-hidden="true">
            <i class="cut" style:width={`${volume.original}%`}></i>
            <i class="out" style:width={`${volume.playing}%`}></i>
          </div>
          <VolumeReadout {volume} />
          {#if volume.original === level}
            <span class="caption muted same">É o seu volume</span>
          {:else if canBeYourVolume(game.loudnessLufs)}
            <button
              class="st-btn st-btn--quiet st-btn--sm"
              type="button"
              aria-label={`Usar o volume de ${game.title}`}
              onclick={() => choose(game.loudnessLufs)}>Usar este</button
            >
          {/if}
        </div>
      {/if}
    {:else}
      <p class="none caption muted">Abra um jogo com o Stapes ligado, e ele aparece aqui com o volume dele.</p>
    {/each}
  </section>
</main>

<style>
  .page {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: var(--space-6) calc(var(--page) - var(--scrollbar)) var(--space-6) var(--page);
    gap: var(--space-6);
  }
  .head {
    display: grid;
    gap: 2px;
  }
  h1,
  p {
    margin: 0;
  }

  .board {
    --columns: minmax(120px, 240px) minmax(0, 1fr) 72px 92px;
    position: relative;
    display: grid;
  }
  .row,
  .line {
    display: grid;
    grid-template-columns: var(--columns);
    column-gap: var(--space-4);
    align-items: center;
  }
  /* A linha do volume do jogador desce da capa do controle até o último jogo. */
  .line {
    position: absolute;
    inset: 40px 0 0;
    z-index: 1;
    pointer-events: none;
  }
  .line i {
    grid-column: 2;
    align-self: stretch;
    width: 2px;
    margin-left: calc(var(--level) * 100% - 1px);
    background: var(--muff-ink);
  }

  .control {
    align-items: start;
    padding-bottom: var(--space-6);
  }
  .picked {
    display: grid;
    justify-items: start;
    gap: var(--space-3);
  }
  .big {
    font: 620 64px/56px var(--font-display);
    font-stretch: 112%;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.03em;
  }
  .scale {
    padding-top: 14px;
  }
  .ends {
    display: flex;
    justify-content: space-between;
  }
  .buttons {
    grid-column: 3 / -1;
    display: grid;
    gap: var(--space-2);
    padding-top: 12px;
  }
  .game {
    min-height: 48px;
    border-top: 1px solid var(--line);
  }
  .who {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .bar {
    position: relative;
    height: 10px;
    background: var(--meter-off);
    border-radius: 1px;
  }
  .bar i {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: 1px;
  }
  .bar .cut {
    background: var(--muff);
  }
  .bar .out {
    background: var(--ink);
  }
  .game .st-btn,
  .same {
    justify-self: end;
    white-space: nowrap;
  }
  .game .st-btn {
    margin-right: -10px;
  }
  .none {
    padding: var(--space-4) 0;
    border-top: 1px solid var(--line);
  }
</style>
