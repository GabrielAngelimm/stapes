<!--
  O painel da bandeja: a tela que o jogador mais vê.
  Ordem fixa: cabeçalho com estado, "Agora", "Recentes", rodapé com a referência.
-->
<script lang="ts">
  import { invoke, isTauri } from "@tauri-apps/api/core";

  import FineTune from "../lib/components/FineTune.svelte";
  import GameRow from "../lib/components/GameRow.svelte";
  import Icon from "../lib/components/Icon.svelte";
  import Cover from "../lib/components/Cover.svelte";
  import GainReadout from "../lib/components/GainReadout.svelte";
  import LevelMeter from "../lib/components/LevelMeter.svelte";
  import MeasureProgress from "../lib/components/MeasureProgress.svelte";
  import Mark from "../lib/components/Mark.svelte";
  import StatusText from "../lib/components/StatusText.svelte";
  import type { EngineLink } from "../lib/engine";
  import { describeGain, describeSession, describeState, formatLufs } from "../lib/format";
  import { DEFAULT_REFERENCE, isCut, sessionLevels } from "../lib/levels";
  import type { MeterFrame, Snapshot } from "../lib/protocol";

  interface Props {
    engine: EngineLink;
    /** O painel está na tela: só então o motor mede o som ao vivo. */
    visible: boolean;
    onsnapshot?: () => void;
  }
  let { engine, visible, onsnapshot }: Props = $props();

  let snapshot = $state<Snapshot | null>(null);
  let meter = $state<MeterFrame | null>(null);

  $effect(() =>
    engine.connect({
      snapshot: (next) => {
        snapshot = next;
        onsnapshot?.();
      },
      meter: (frame) => (meter = frame),
    }),
  );
  $effect(() => {
    engine.watch("meters", visible);
    // Ao reabrir, o painel não mostra o som de quando foi escondido.
    if (!visible) meter = null;
  });

  const now = $derived(snapshot?.sessions[0] ?? null);
  const referenceLufs = $derived(snapshot?.referenceLufs ?? DEFAULT_REFERENCE);
  const status = $derived(now ? describeState(now.state) : { text: "Em espera", tone: "idle" as const });
  const plate = $derived(status.tone === "on" ? "muff" : status.tone === "idle" && snapshot?.pausedUntilMs ? "dim" : "ink");
  // O painel se esconde sozinho quando a janela principal recebe o foco.
  const openMain = () => isTauri() && void invoke("open_main");
</script>

<div class="st-flyout" class:st-rise={visible} role="dialog" aria-label="Stapes">
  <header class="st-flyout__head">
    <Mark size={20} {plate} />
    <span class="heading brand">Stapes</span>
    <span class="grow"></span>
    <StatusText text={status.text} tone={status.tone} />
  </header>

  <div class="st-section">
    <span class="label">Agora</span>
  </div>

  {#if now}
    <section class="st-now" aria-label={now.title}>
      <div class="st-now__top">
        <Cover game={now.game} title={now.title} art={now.art} large />
        <div class="text">
          <div class="heading title-line">{now.title}</div>
          <div class="caption muted">{describeSession(now)}</div>
          <GainReadout gainDb={now.gainDb} note={describeGain(now.gainDb, now.state.kind === "measuring")} />
        </div>
      </div>
      <LevelMeter {...sessionLevels(now, meter)} {referenceLufs} large showScale />
      {#if now.state.kind === "measuring"}
        <MeasureProgress {...now.state} />
      {:else if now.loudnessLufs !== null}
        <!-- O ajuste fino só vale depois que o motor sabe o volume do jogo. -->
        <div class="tune">
          <span class="caption muted">Ajuste fino</span>
          <FineTune
            value={now.adjustmentDb}
            label={`Ajuste fino de ${now.title}`}
            canRaise={isCut(now.gainDb)}
            onchange={(db) => engine.send({ type: "setAdjustment", game: now.game, db })}
          />
        </div>
      {/if}
    </section>
  {:else}
    <section class="st-now empty">
      {#if snapshot && snapshot.steamGames === 0}
        <!-- Sem a Steam, o Stapes não sabe quais programas são jogos: melhor dizer do que parecer ligado. -->
        <p class="heading">Nenhum jogo da Steam neste PC</p>
        <p class="caption muted">Por enquanto, o Stapes protege os jogos instalados pela Steam.</p>
      {:else}
        <p class="heading">Nenhum jogo aberto</p>
        <p class="caption muted">O próximo que abrir já entra protegido.</p>
      {/if}
    </section>
  {/if}

  {#if snapshot && snapshot.recent.length > 0}
    <div class="st-section"><span class="label">Recentes</span></div>
    <div class="st-list">
      {#each snapshot.recent as game (game.game)}
        <GameRow {game} />
      {/each}
    </div>
  {/if}

  <footer class="st-flyout__foot">
    <span class="caption muted">Referência <span class="readout ref">{formatLufs(referenceLufs)}</span></span>
    <button class="st-btn st-btn--quiet st-btn--sm" type="button" onclick={openMain}><Icon name="open" />Abrir o Stapes</button>
  </footer>
</div>

<style>
  .brand {
    font-stretch: 112%;
  }
  .grow {
    flex: 1;
  }
  .text {
    min-width: 0;
  }
  .text :global(.st-gain) {
    margin-top: 6px;
  }
  .title-line {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tune {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .empty {
    gap: 2px;
  }
  .empty p {
    margin: 0;
  }
  .ref {
    color: var(--ink);
    font-size: 13px;
  }
</style>
