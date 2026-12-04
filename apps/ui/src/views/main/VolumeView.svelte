<!--
  "Seu volume": o mais alto que um jogo pode tocar. O controle e os jogos dividem a mesma escala,
  e a linha amarela passa por todos: o que fica depois dela é o que o Stapes tira. Enquanto o
  jogador arrasta, a cena e os jogos acompanham.
-->
<script lang="ts">
  import Cover from "../../lib/components/Cover.svelte";
  import Icon from "../../lib/components/Icon.svelte";
  import LevelBar from "../../lib/components/LevelBar.svelte";
  import Slider from "../../lib/components/Slider.svelte";
  import VolumeReadout from "../../lib/components/VolumeReadout.svelte";
  import { NEVER_LOWERED, describeLevel } from "../../lib/format";
  import {
    LEVEL_MAX,
    YOUR_VOLUME,
    clampTo,
    gainFor,
    gameVolume,
    measuredGames,
    toLevel,
    toLufs,
  } from "../../lib/levels";
  import type { GameKey, LibraryGame, ToEngine } from "../../lib/protocol";
  import { ScenePlayer } from "../../lib/scene.svelte";

  interface Props {
    games: LibraryGame[];
    referenceLufs: number;
    /** O jogador já escolheu, ou o Stapes ainda usa o padrão? */
    chosen: boolean;
    send: (message: ToEngine) => void;
    /** Abre o detalhe de um jogo. */
    onopen: (game: GameKey) => void;
  }
  let { games, referenceLufs, chosen, send, onopen }: Props = $props();

  /** O número enquanto o jogador arrasta; o motor só recebe quando ele solta. */
  let dragging = $state<number | null>(null);
  const level = $derived(dragging ?? clampTo(YOUR_VOLUME, Math.round(toLevel(referenceLufs))));
  const lufs = $derived(toLufs(level));

  const scene = new ScenePlayer();
  $effect(() => () => scene.stop());
  $effect(() => scene.follow(lufs));

  const choose = (reference: number) => send({ type: "setReference", lufs: reference });

  /** Cada jogo medido, com o volume que ele teria neste ponto do controle. */
  const rows = $derived(
    measuredGames(games).flatMap((game) => {
      const gainDb = game.ignored ? 0 : gainFor(game.loudnessLufs, game.adjustmentDb, lufs);
      const volume = gameVolume({ loudnessLufs: game.loudnessLufs, gainDb });
      return volume ? [{ game, volume }] : [];
    }),
  );
  const summary = $derived.by(() => {
    const lowered = rows.filter(({ volume }) => volume.lowered).length;
    const kept = rows.length - lowered;
    const parts = [
      lowered > 0 && `${lowered} ${lowered === 1 ? "baixado" : "baixados"}`,
      kept > 0 && `${kept} como ${kept === 1 ? "está" : "estão"}`,
    ];
    return parts.filter(Boolean).join(", ");
  });
</script>

<main class="st-page st-scroll st-rise">
  <div class="st-head">
    <h1 class="title">Seu volume</h1>
    <p class="caption muted">Um jogo mais alto que isso é baixado até aqui. Um mais baixo fica como está.</p>
  </div>

  <section class="board" style:--level={level / LEVEL_MAX} aria-label="Escolher o seu volume">
    <div class="line" aria-hidden="true"><i></i></div>

    <div class="row control">
      <div class="picked">
        <output class="big" id="your-volume">{level}</output>
        <p class="caption muted">{describeLevel(level)}</p>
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
      <div class="listen">
        <button class="st-btn" type="button" onclick={() => (scene.playing ? scene.stop() : void scene.play(lufs))}>
          {#if scene.playing}<Icon name="stop" />Parar{:else}<Icon name="play" />Ouvir uma cena{/if}
        </button>
        <p class="caption muted">{scene.playing ? "Arraste até ficar confortável." : "Passos, música e uma explosão ao longe. Começa baixinho."}</p>
      </div>
    </div>

    <div class="row games">
      <h2 class="heading">Seus jogos</h2>
      {#if rows.length > 0}
        <span class="caption muted effect">{summary}</span>
      {/if}
    </div>
    {#each rows as { game, volume } (game.game)}
      <button class="row game" type="button" onclick={() => onopen(game.game)}>
        <span class="who">
          <Cover game={game.game} title={game.title} art={game.art} />
          <span class="names">
            <span class="st-row__name">{game.title}</span>
            {#if game.ignored}<span class="st-row__meta">{NEVER_LOWERED}</span>{/if}
          </span>
        </span>
        <LevelBar {volume} />
        <span class="effect"><VolumeReadout {volume} /></span>
      </button>
    {:else}
      <p class="none caption muted">Abra um jogo com o Stapes ligado, e ele aparece aqui com o volume dele.</p>
    {/each}
  </section>
</main>

<style>
  .board {
    --columns: minmax(120px, 248px) minmax(0, 1fr) 176px;
    position: relative;
    display: grid;
  }
  .row,
  .line {
    display: grid;
    grid-template-columns: var(--columns);
    column-gap: var(--space-6);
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
    padding-bottom: var(--space-8);
  }
  .picked {
    display: grid;
    justify-items: start;
    gap: var(--space-2);
  }
  .picked .st-btn {
    margin-top: var(--space-2);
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
  .listen {
    display: grid;
    gap: var(--space-2);
    padding-top: 12px;
  }
  .caption {
    text-wrap: pretty;
  }

  .games {
    padding-bottom: var(--space-2);
  }
  .effect {
    grid-column: 3;
    justify-self: end;
    white-space: nowrap;
  }
  .game {
    min-height: 48px;
    padding: 0;
    border: 0;
    border-top: 1px solid var(--line);
    background: transparent;
    color: var(--ink);
    font: inherit;
    text-align: left;
  }
  /* O destaque passa das bordas, para o conteúdo continuar alinhado com o controle. */
  .game {
    position: relative;
    isolation: isolate;
  }
  .game::before {
    content: "";
    position: absolute;
    inset: 0 -10px;
    z-index: -1;
    border-radius: var(--radius-sm);
  }
  .game:hover::before {
    background: var(--surface);
  }
  .who {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .names {
    display: grid;
    min-width: 0;
  }
  .none {
    padding: var(--space-4) 0;
    border-top: 1px solid var(--line);
  }
</style>
