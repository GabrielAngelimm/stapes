<!--
  O detalhe de um jogo: em que volume ele toca e por quê, o volume só dele e o que dá para fazer.
  LUFS e dB ficam em "Detalhes técnicos".
-->
<script lang="ts">
  import Cover from "../../lib/components/Cover.svelte";
  import GameVolumeStep from "../../lib/components/GameVolumeStep.svelte";
  import Icon from "../../lib/components/Icon.svelte";
  import LevelMeter from "../../lib/components/LevelMeter.svelte";
  import MeasureProgress from "../../lib/components/MeasureProgress.svelte";
  import NeverLower from "../../lib/components/NeverLower.svelte";
  import VolumeReadout from "../../lib/components/VolumeReadout.svelte";
  import {
    describeLouder,
    describeSource,
    describeVolume,
    describeWhen,
    formatLevel,
    formatTechnical,
  } from "../../lib/format";
  import { gameImage, reveal } from "../../lib/image.svelte";
  import { gainFor, gameVolume, isAdjusted, toLevel } from "../../lib/levels";
  import type { LibraryGame, SessionView, ToEngine } from "../../lib/protocol";

  interface Props {
    game: LibraryGame;
    session: SessionView | undefined;
    referenceLufs: number;
    send: (message: ToEngine) => void;
    onclose: () => void;
  }
  let { game, session, referenceLufs, send, onclose }: Props = $props();

  const banner = gameImage(() => game.art.banner);

  const loudness = $derived(session?.loudnessLufs ?? game.loudnessLufs);
  const gain = $derived(session?.gainDb ?? game.gainDb ?? 0);
  const adjustment = $derived(session?.adjustmentDb ?? game.adjustmentDb);
  const measuring = $derived(session?.state.kind === "measuring" ? session.state : null);
  const volume = $derived(gameVolume({ loudnessLufs: loudness, gainDb: gain }));
  const adjusted = $derived(!game.ignored && isAdjusted(adjustment));
  /** O volume em que o jogo tocaria sem o ajuste do jogador. */
  const automatic = $derived(loudness === null ? null : formatLevel(loudness + gainFor(loudness, 0, referenceLufs)));
  const isYourVolume = $derived(loudness !== null && Math.round(toLevel(loudness)) === Math.round(toLevel(referenceLufs)));

  const when = $derived(
    session
      ? "Tocando agora"
      : game.lastSeenMs === null
        ? "Nunca aberto com o Stapes"
        : `Aberto ${describeWhen(game.lastSeenMs, Date.now())}`,
  );

  /** O jogador pediu "Medir de novo" com o jogo aberto: o volume de agora vale até ele fechar. */
  const waitsForMeasure = $derived(loudness !== null && game.loudnessLufs === null);

  /** Sempre duas frases, uma por linha: mudar o volume do jogo não empurra o que vem embaixo. */
  const explanation = $derived.by((): [string, string] => {
    if (game.ignored) return ["O Stapes nunca baixa este jogo.", "Ele toca no volume que você deixou nele."];
    if (waitsForMeasure) return ["Este volume vale até o jogo fechar.", "Na próxima vez, o Stapes mede de novo."];
    if (measuring) return ["O jogo abre mais baixo até ser medido.", "Carregamento e silêncio não contam."];
    if (loudness === null) return ["O jogo abre mais baixo até ser medido.", "Depois, nunca passa do seu volume."];
    const reason = describeVolume({ loudnessLufs: loudness, gainDb: gain, adjustmentDb: adjustment }, referenceLufs);
    if (adjusted) return [`${reason}.`, `Sem ele, o jogo tocaria em ${automatic}.`];
    if (volume?.lowered) return [`${reason}.`, `Sem o Stapes, seria ${describeLouder(-gain)}.`];
    if (isYourVolume) return [`${reason}.`, "O Stapes não precisa mexer nele."];
    return [`${reason} que o seu volume.`, "O Stapes nunca aumenta o som de um jogo."];
  });

  const canRemeasure = $derived(!game.ignored && !waitsForMeasure);
</script>

<aside class="detail st-scroll" aria-label={game.title}>
  <button class="close" class:over-art={banner.url} type="button" aria-label="Fechar o detalhe" onclick={onclose}>
    <Icon name="close" />
  </button>
  <!-- Outro jogo escolhido: o conteúdo troca com um esmaecer rápido, e a arte surge quando carrega. -->
  {#key game.game}
    {#if banner.url}
      <img class="banner st-reveal" src={banner.url} alt="" decoding="async" use:reveal onerror={banner.fail} />
    {/if}

    <div class="content st-fade">
      <div class="d-top">
        {#if !banner.url}
          <Cover game={game.game} title={game.title} art={game.art} large />
        {/if}
        <div class="who">
          <h2 class="t">{game.title}</h2>
          <div class="caption muted">{when}</div>
        </div>
      </div>

      <!-- Medido ou não, cada coisa fica no mesmo lugar: medir de novo não puxa a tela para cima. -->
      <div class="volume">
        <div class="st-figure">
          {#if measuring}<MeasureProgress {...measuring} />{:else}<VolumeReadout {volume} large />{/if}
        </div>
        <LevelMeter inputLufs={loudness} outputLufs={loudness === null ? null : loudness + gain} {referenceLufs} labelled />
      </div>
      <p class="caption muted st-lines">
        {#each explanation as line (line)}<span>{line}</span>{/each}
      </p>
      <GameVolumeStep
        title={game.title}
        loudnessLufs={loudness}
        adjustmentDb={adjustment}
        {referenceLufs}
        ignored={game.ignored}
        onchange={(db) => send({ type: "setAdjustment", game: game.game, db })}
      />
    </div>

    <div class="acts st-fade">
      <NeverLower
        loudnessLufs={loudness}
        {referenceLufs}
        ignored={game.ignored}
        playing={session !== undefined}
        onchange={(ignored) => send({ type: ignored ? "ignore" : "protect", game: game.game })}
      />
      {#if loudness !== null && game.source.kind !== "community"}
        <!-- Sem uso agora, a linha apaga no lugar: as de baixo não sobem. -->
        <button class="st-act" type="button" disabled={!canRemeasure} onclick={() => send({ type: "remeasure", game: game.game })}>
          <span>Medir de novo</span>
          <span class="caption">Se você mudou o volume dentro do jogo.</span>
        </button>
      {/if}
      {#if loudness !== null}
        <details>
          <summary class="st-act">Detalhes técnicos<Icon name="chevron" /></summary>
          <dl class="caption">
            <div><dt>Volume do jogo</dt><dd class="readout-sm">{formatTechnical(loudness, "LUFS")}</dd></div>
            <div><dt>Mudança do Stapes</dt><dd class="readout-sm">{formatTechnical(gain, "dB")}</dd></div>
            <div><dt>Origem</dt><dd>{describeSource(session?.source ?? game.source)}</dd></div>
          </dl>
        </details>
      {/if}
    </div>
  {/key}
</aside>

<style>
  .detail {
    --inset: 20px;
    position: relative;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border-left: 1px solid var(--line);
    min-height: 0;
    /* A arte vai até a borda: só há vão para a rolagem quando ela é precisa. */
    scrollbar-gutter: auto;
  }
  /* A proporção da arte da Steam. Numa janela baixa ela é menor, mas nunca muda com o que está
     embaixo: senão, abrir "Detalhes técnicos" puxaria tudo para cima. */
  .banner {
    flex: none;
    display: block;
    width: 100%;
    height: clamp(96px, 20vh, 146px);
    object-fit: cover;
  }
  .content {
    flex: none;
    display: grid;
    gap: var(--space-4);
    padding: var(--space-4) var(--inset) var(--inset);
  }
  .volume {
    display: grid;
    gap: 14px;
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
    font: 620 18px/22px var(--font-display);
    font-stretch: 112%;
    letter-spacing: -0.01em;
    overflow-wrap: anywhere;
    text-wrap: balance;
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

  .acts {
    flex: none;
    border-bottom: 1px solid var(--line);
  }
  summary {
    grid-template-columns: 1fr auto;
    align-items: center;
    list-style: none;
  }
  summary :global(svg) {
    width: 14px;
    height: 14px;
    /* O desenho da seta tem um respiro à direita: sem ele, ela termina na margem. */
    margin-right: -4px;
    color: var(--ink-muted);
    transition: transform 0.12s;
  }
  details[open] summary :global(svg) {
    transform: rotate(90deg);
  }
  dl {
    display: grid;
    gap: 6px;
    padding: 2px var(--inset) var(--space-4);
  }
  dl > div {
    display: flex;
    justify-content: space-between;
    gap: var(--space-3);
  }
  dt {
    color: var(--ink-muted);
  }
</style>
