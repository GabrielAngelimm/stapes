<!--
  O detalhe de um jogo: quanto o Stapes corta e por quê, os fatos, o ajuste fino e as ações.
  Cada texto explica a regra em vez de só mostrar o número.
-->
<script lang="ts">
  import Cover from "../../lib/components/Cover.svelte";
  import FineTune from "../../lib/components/FineTune.svelte";
  import Icon from "../../lib/components/Icon.svelte";
  import {
    describeSource,
    describeState,
    describeWhen,
    formatGain,
    formatLufs,
    formatLufsValue,
  } from "../../lib/format";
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

  const loudness = $derived(session?.loudnessLufs ?? game.loudnessLufs);
  const gain = $derived(session?.gainDb ?? game.gainDb);
  const measuring = $derived(session?.state.kind === "measuring");
  const cut = $derived(gain !== null && Math.round(gain * 10) < 0);
  const below = $derived(!session && isBelowReference(game, referenceLufs));
  const near = $derived(!session && isNearReference(game, referenceLufs));
  const adjustment = $derived(session?.adjustmentDb ?? game.adjustmentDb);
  /** Só o ajuste fino corta este jogo: sem ele, o Stapes o deixaria como está. */
  const cutByPlayer = $derived(cut && loudness !== null && loudness <= referenceLufs + marginDb);
  const fromHere = $derived(game.source.kind === "measured" || game.source.kind === "adjusted");

  const when = $derived(
    session
      ? `Steam · ${describeState(session.state).text.toLowerCase()} agora`
      : game.lastSeenMs === null
        ? "Steam · nunca aberto com o Stapes"
        : `Steam · última sessão ${describeWhen(game.lastSeenMs, Date.now())}`,
  );

  const gainNote = $derived(
    game.ignored ? "sem Stapes" : measuring ? "enquanto mede" : gain === null ? "na primeira abertura" : cut ? "cortados do jogo" : "sem corte",
  );

  const explanation = $derived.by(() => {
    if (game.ignored)
      return "O Stapes não mexe no volume deste jogo. Ele toca no volume que você deixou no Windows.";
    if (measuring)
      return "O jogo está atrás do escudo enquanto o Stapes ouve 20 segundos de som de verdade. Telas de carregamento e silêncio não contam.";
    if (loudness === null)
      return `Na próxima vez que abrir, o jogo entra ${Math.abs(blindShieldDb)} dB mais baixo enquanto o Stapes mede o volume dele. Telas de carregamento e silêncio não contam.`;
    if (below)
      return "Este jogo já toca abaixo da sua referência. O Stapes nunca aumenta o volume de um jogo, então ele fica do jeito que você deixou.";
    if (near)
      return `Este jogo toca um pouco acima da sua referência, mas menos de ${marginDb} dB. No modo contra susto, ele fica do jeito que você deixou.`;
    if (cutByPlayer)
      return `Sem o ajuste fino, o Stapes não cortaria este jogo. O seu ajuste tira ${formatGain(Math.abs(adjustment)).replace("+", "")} do volume que você deixou no Windows.`;
    if (cut && marginDb > 0)
      return `O jogo abre perto de ${formatLufs(loudness)}, bem acima da sua referência de ${formatLufs(referenceLufs)}. O Stapes tira o que passa de ${marginDb} dB acima dela, e nunca sobe acima do volume que você deixou no Windows.`;
    if (cut)
      return `O jogo toca perto de ${formatLufs(loudness)}. O Stapes tira o que passa da sua referência de ${formatLufs(referenceLufs)}, e nunca sobe acima do volume que você deixou no Windows.`;
    return "Com o seu ajuste fino, o jogo toca no volume que você deixou no Windows.";
  });

  const shownGain = $derived(game.ignored ? null : measuring ? (session?.gainDb ?? blindShieldDb) : gain === null ? blindShieldDb : gain);
  const canTune = $derived(!game.ignored && loudness !== null && !measuring);
  // O Stapes só abaixa: sem corte, não há para onde subir.
  const canRaise = $derived(gain !== null && Math.round(gain * 10) < 0);
</script>

<aside class="detail" aria-label={game.title}>
  <div class="d-top">
    <Cover game={game.game} title={game.title} src={game.cover} large />
    <div class="who">
      <div class="t">{game.title}</div>
      <div class="caption muted">{when}</div>
    </div>
    <button class="st-btn st-btn--quiet st-btn--sm st-btn--icon close" type="button" aria-label="Fechar o detalhe" onclick={onclose}>
      <Icon name="close" />
    </button>
  </div>

  <div class="d-gain">
    <div class="row">
      <span class="readout-lg" class:gain={shownGain !== null && Math.round(shownGain * 10) < 0} class:muted={shownGain === null || Math.round(shownGain * 10) >= 0}>
        {shownGain === null ? "—" : formatGain(shownGain)}
      </span>
      <span class="caption muted">{gainNote}</span>
    </div>
    <p class="explain caption">{explanation}</p>
  </div>

  <div class="facts">
    <div class="fact">
      <span class="caption muted">Medido</span>
      <span class="readout-sm">{loudness === null ? "—" : `${formatLufsValue(loudness)} LUFS`}</span>
    </div>
    <div class="fact">
      <span class="caption muted">Origem</span>
      <span class="caption">{loudness === null ? "Ainda sem medição" : describeSource(session?.source ?? game.source)}</span>
    </div>
    <div class="fact">
      <span class="caption muted">Sua referência</span>
      <span class="readout-sm">{formatLufs(referenceLufs)}</span>
    </div>
  </div>

  {#if canTune}
    <div class="opt">
      <span class="txt">
        <span class="caption" id="fine-tune">Ajuste fino</span>
        <span class="caption muted">Só abaixa. Fica salvo para este jogo.</span>
      </span>
      <FineTune
        value={adjustment}
        label={`Ajuste fino de ${game.title}`}
        {canRaise}
        onchange={(db) => send({ type: "setAdjustment", game: game.game, db })}
      />
    </div>
  {/if}

  <div class="acts">
    {#if game.ignored}
      <button class="st-btn st-btn--sm" type="button" onclick={() => send({ type: "unignore", game: game.game })}>
        Proteger este jogo
      </button>
    {:else}
      {#if fromHere && loudness !== null}
        {#if remeasureAsked}
          <span class="caption muted asked">Mede de novo na próxima vez que o jogo abrir.</span>
        {:else}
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
      {/if}
      <button class="st-btn st-btn--quiet st-btn--sm" type="button" onclick={() => send({ type: "ignore", game: game.game })}>
        Não é um jogo
      </button>
    {/if}
  </div>
</aside>

<style>
  .detail {
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: var(--space-6) 20px 20px;
    background: var(--surface);
    border-left: 1px solid var(--line);
    min-height: 0;
    overflow-y: auto;
  }
  .d-top {
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) auto;
    gap: var(--space-3);
    align-items: center;
  }
  .who {
    min-width: 0;
  }
  .t {
    font: 620 18px/22px var(--font-display);
    font-stretch: 112%;
    letter-spacing: -0.01em;
    overflow-wrap: anywhere;
  }
  .close {
    align-self: start;
  }
  .d-gain {
    display: grid;
    gap: 6px;
  }
  .row {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
  }
  .explain {
    margin: 0;
    color: var(--ink-muted);
  }
  .facts {
    display: grid;
  }
  .fact {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-3);
    padding: 7px 0;
    border-top: 1px solid var(--line);
  }
  .fact:last-child {
    border-bottom: 1px solid var(--line);
  }
  .opt {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .txt {
    display: grid;
    gap: 2px;
  }
  .opt :global(.st-step) {
    flex: none;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin-top: auto;
  }
  .asked {
    flex: 1 1 100%;
  }
</style>
