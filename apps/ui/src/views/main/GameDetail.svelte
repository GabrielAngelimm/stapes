<!--
  O detalhe de um jogo: quanto o Stapes corta e por quê, o ajuste fino e as ações.
  Cada texto explica a regra em vez de só mostrar o número.
-->
<script lang="ts">
  import Cover from "../../lib/components/Cover.svelte";
  import FineTune from "../../lib/components/FineTune.svelte";
  import GainReadout from "../../lib/components/GainReadout.svelte";
  import Icon from "../../lib/components/Icon.svelte";
  import LevelMeter from "../../lib/components/LevelMeter.svelte";
  import MeasureProgress from "../../lib/components/MeasureProgress.svelte";
  import {
    describeGain,
    describeSource,
    describeWhen,
    formatAmount,
    formatLufs,
    formatLufsValue,
    formatWholeDb,
  } from "../../lib/format";
  import { gameImage } from "../../lib/image.svelte";
  import { isCut } from "../../lib/levels";
  import { isBelowReference, isNearReference } from "../../lib/library";
  import type { LibraryGame, SessionView, ToEngine } from "../../lib/protocol";

  interface Props {
    game: LibraryGame;
    session: SessionView | undefined;
    referenceLufs: number;
    /** O ganho da primeira abertura, enquanto o Stapes mede. */
    blindShieldDb: number;
    /** Quanto acima da referência o modo atual deixa um jogo tocar (0 em "Nivelar todos"). */
    marginDb: number;
    send: (message: ToEngine) => void;
    onclose: () => void;
  }
  let { game, session, referenceLufs, blindShieldDb, marginDb, send, onclose }: Props = $props();

  /** Depois de "Medir de novo", até a próxima sessão: a ação foi feita e o texto diz o que vem. */
  let remeasureAsked = $state(false);
  $effect(() => {
    void game.game;
    remeasureAsked = false;
  });

  const banner = gameImage(() => game.art.banner);

  const loudness = $derived(session?.loudnessLufs ?? game.loudnessLufs);
  const gain = $derived(session?.gainDb ?? game.gainDb);
  const measuring = $derived(session?.state.kind === "measuring" ? session.state : null);
  const cut = $derived(isCut(gain));
  const below = $derived(!session && isBelowReference(game, referenceLufs));
  const near = $derived(!session && isNearReference(game, referenceLufs));
  const adjustment = $derived(session?.adjustmentDb ?? game.adjustmentDb);
  /** Só o ajuste fino corta este jogo: sem ele, o Stapes o deixaria como está. */
  const cutByPlayer = $derived(cut && loudness !== null && loudness <= referenceLufs + marginDb);
  const fromHere = $derived(game.source.kind === "measured" || game.source.kind === "adjusted");

  const when = $derived(
    session
      ? "Tocando agora"
      : game.lastSeenMs === null
        ? "Nunca aberto com o Stapes"
        : `Aberto ${describeWhen(game.lastSeenMs, Date.now())}`,
  );

  /** Um jogo ainda sem volume conhecido vai abrir atrás do escudo. */
  const shownGain = $derived(game.ignored ? null : (gain ?? blindShieldDb));
  const gainNote = $derived(
    game.ignored
      ? "sem Stapes"
      : gain === null
        ? "na próxima abertura"
        : describeGain(gain, measuring !== null),
  );

  const explanation = $derived.by(() => {
    if (game.ignored)
      return "O Stapes não mexe no volume deste jogo. Ele toca no volume que você deixou no Windows.";
    if (measuring)
      return `O jogo fica mais baixo enquanto o Stapes ouve ${measuring.neededSeconds} segundos de som de verdade. Telas de carregamento e silêncio não contam.`;
    if (loudness === null)
      return `Na próxima vez que abrir, o jogo entra ${formatWholeDb(blindShieldDb)} mais baixo enquanto o Stapes mede o volume dele. Telas de carregamento e silêncio não contam.`;
    if (below)
      return "Este jogo já toca abaixo da sua referência. O Stapes nunca aumenta o volume de um jogo, então ele fica do jeito que você deixou.";
    if (near)
      return `Este jogo toca um pouco acima da sua referência, mas menos de ${formatWholeDb(marginDb)}. No modo contra susto, ele fica do jeito que você deixou.`;
    if (cutByPlayer)
      return `Sem o ajuste fino, o Stapes não cortaria este jogo. O seu ajuste tira ${formatAmount(adjustment)} do volume que você deixou no Windows.`;
    if (cut && marginDb > 0)
      return `O jogo abre perto de ${formatLufs(loudness)}, bem acima da sua referência. O Stapes tira o que passa de ${formatWholeDb(marginDb)} acima dela, e nunca sobe acima do volume que você deixou no Windows.`;
    if (cut)
      return `O jogo toca perto de ${formatLufs(loudness)}. O Stapes tira o que passa da sua referência, e nunca sobe acima do volume que você deixou no Windows.`;
    return "Com o seu ajuste fino, o jogo toca no volume que você deixou no Windows.";
  });

  const canTune = $derived(!game.ignored && loudness !== null && !measuring);
</script>

<aside class="detail st-scroll st-slide" aria-label={game.title}>
  <button class="close" class:over-art={banner.url} type="button" aria-label="Fechar o detalhe" onclick={onclose}>
    <Icon name="close" />
  </button>
  {#if banner.url}
    <img class="banner" src={banner.url} alt="" decoding="async" onerror={banner.fail} />
  {/if}

  <div class="content">
    <div class="d-top">
      {#if !banner.url}
        <Cover game={game.game} title={game.title} art={game.art} large />
      {/if}
      <div class="who">
        <h2 class="t">{game.title}</h2>
        <div class="caption muted">{when}</div>
      </div>
    </div>

    <div class="d-gain">
      <GainReadout gainDb={shownGain} note={gainNote} />
      {#if measuring}
        <MeasureProgress {...measuring} />
      {:else if loudness !== null && !game.ignored}
        <LevelMeter inputLufs={loudness} outputLufs={loudness + (gain ?? 0)} {referenceLufs} showScale />
      {/if}
      <p class="explain caption">{explanation}</p>
    </div>

    {#if loudness !== null}
      <dl class="facts caption">
        <div class="fact">
          <dt>Volume do jogo</dt>
          <dd class="readout-sm">{formatLufsValue(loudness)} LUFS</dd>
        </div>
        <div class="fact">
          <dt>Origem</dt>
          <dd>{describeSource(session?.source ?? game.source)}</dd>
        </div>
        {#if canTune}
          <div class="fact tune">
            <dt>Ajuste fino</dt>
            <dd>
              <FineTune
                value={adjustment}
                label={`Ajuste fino de ${game.title}`}
                canRaise={cut}
                onchange={(db) => send({ type: "setAdjustment", game: game.game, db })}
              />
            </dd>
          </div>
        {/if}
      </dl>
    {/if}

    <div class="acts">
      {#if game.ignored}
        <button class="st-btn st-btn--sm" type="button" onclick={() => send({ type: "unignore", game: game.game })}>
          Proteger este jogo
        </button>
      {:else}
        {#if remeasureAsked}
          <span class="caption muted asked">Mede de novo na próxima vez que o jogo abrir.</span>
        {:else if fromHere && loudness !== null}
          <button
            class="st-btn st-btn--sm"
            type="button"
            onclick={() => {
              remeasureAsked = true;
              send({ type: "remeasure", game: game.game });
            }}
          >
            <Icon name="refresh" />Medir de novo
          </button>
        {/if}
        <button class="st-btn st-btn--quiet st-btn--sm" type="button" onclick={() => send({ type: "ignore", game: game.game })}>
          Não é um jogo
        </button>
      {/if}
    </div>
  </div>
</aside>

<style>
  .detail {
    position: relative;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border-left: 1px solid var(--line);
    min-height: 0;
    /* A arte vai até a borda: só há vão para a rolagem quando ela é precisa. */
    scrollbar-gutter: auto;
  }
  /* A proporção da arte da Steam. Numa janela baixa, ela encolhe antes de o detalhe rolar. */
  .banner {
    display: block;
    width: 100%;
    aspect-ratio: 460 / 215;
    min-height: 96px;
    object-fit: cover;
    flex: 0 1 auto;
  }
  .content {
    flex: 1 0 auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding: var(--space-4) 20px 20px;
  }
  .d-top {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .who {
    display: grid;
    gap: var(--space-1);
    min-width: 0;
  }
  .t {
    margin: 0;
    font: 620 18px/22px var(--font-display);
    font-stretch: 112%;
    letter-spacing: -0.01em;
    overflow-wrap: anywhere;
  }
  .close {
    position: absolute;
    top: var(--space-2);
    right: var(--space-2);
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    padding: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--ink-muted);
  }
  .close:hover {
    background: var(--control);
    color: var(--ink);
  }
  /* Sobre a arte, que pode ser de qualquer cor, o botão leva o próprio fundo. */
  .close.over-art {
    background: rgb(15 17 19 / 72%);
    color: #f3efe6;
  }
  .close.over-art:hover {
    background: rgb(15 17 19 / 92%);
  }
  .d-gain {
    display: grid;
    gap: 14px;
  }
  .explain {
    margin: 0;
    color: var(--ink-muted);
    text-wrap: pretty;
  }
  .facts {
    display: grid;
    margin: 0;
  }
  .fact {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    min-height: 34px;
    border-top: 1px solid var(--line);
  }
  .fact:last-child {
    border-bottom: 1px solid var(--line);
  }
  .tune {
    min-height: 44px;
  }
  dt {
    color: var(--ink-muted);
  }
  dd {
    margin: 0;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin-top: auto;
  }
  /* Sozinho, o texto do botão sem fundo começa na mesma margem do resto. */
  .acts > .st-btn--quiet:first-child {
    margin-left: -10px;
  }
  .asked {
    flex: 1 1 100%;
  }
</style>
