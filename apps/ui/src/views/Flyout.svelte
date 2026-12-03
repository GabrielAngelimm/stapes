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
  import LevelMeter from "../lib/components/LevelMeter.svelte";
  import Mark from "../lib/components/Mark.svelte";
  import StatusText from "../lib/components/StatusText.svelte";
  import type { EngineLink } from "../lib/engine";
  import {
    describeSource,
    describeState,
    describeWhen,
    formatGainValue,
    formatLufs,
  } from "../lib/format";
  import type { MeterFrame, Snapshot } from "../lib/protocol";

  let { engine, onsnapshot }: { engine: EngineLink; onsnapshot?: () => void } = $props();

  let snapshot = $state<Snapshot | null>(null);
  let meter = $state<MeterFrame | null>(null);

  $effect(() => {
    const disconnect = engine.connect({
      snapshot: (next) => {
        snapshot = next;
        onsnapshot?.();
      },
      meter: (frame) => (meter = frame),
    });
    engine.send({ type: "watchMeters", enabled: true });
    return () => {
      engine.send({ type: "watchMeters", enabled: false });
      disconnect();
    };
  });

  const now = $derived(snapshot?.sessions[0] ?? null);
  const status = $derived(now ? describeState(now.state) : { text: "Em espera", tone: "idle" as const });
  const plate = $derived(status.tone === "on" ? "muff" : status.tone === "idle" && snapshot?.pausedUntilMs ? "dim" : "ink");
  // O painel se esconde sozinho quando a janela principal recebe o foco.
  const openMain = () => isTauri() && void invoke("open_main");
  const liveMeter = $derived(meter && now && meter.session === now.id ? meter : null);
</script>

<div class="st-flyout" role="dialog" aria-label="Stapes">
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
        <Cover game={now.game} title={now.title} large />
        <div class="text">
          <div class="heading title-line">{now.title}</div>
          <div class="caption muted">{describeSource(now.source)}</div>
        </div>
        <div class="readout-lg" class:gain={Math.round(now.gainDb * 10) < 0} class:muted={Math.round(now.gainDb * 10) >= 0}>
          {formatGainValue(now.gainDb)}<span class="readout muted unit">dB</span>
        </div>
      </div>
      <LevelMeter
        inputLufs={liveMeter?.inputLufs ?? now.loudnessLufs ?? -40}
        outputLufs={liveMeter?.outputLufs ?? (now.loudnessLufs ?? -40) + now.gainDb}
        referenceLufs={snapshot?.referenceLufs ?? -21}
        large
        showScale
      />
      <div class="tune">
        <span class="caption muted">Ajuste fino</span>
        {#if now.loudnessLufs === null}
          <!-- O ajuste fino só vale depois que o motor sabe o volume do jogo. -->
          <span class="caption muted">Disponível depois da medição</span>
        {:else}
          <FineTune
            value={now.adjustmentDb}
            label={`Ajuste fino de ${now.title}`}
            canRaise={Math.round(now.gainDb * 10) < 0}
            onchange={(db) => engine.send({ type: "setAdjustment", game: now.game, db })}
          />
        {/if}
      </div>
    </section>
  {:else}
    <section class="st-now empty">
      {#if snapshot && snapshot.steamGames === 0}
        <!-- Sem a Steam, o Stapes não sabe quais programas são jogos: melhor dizer do que parecer ligado. -->
        <div>
          <p class="body">Nenhum jogo da Steam encontrado neste PC.</p>
          <p class="caption muted">Por enquanto, o Stapes protege os jogos instalados pela Steam.</p>
        </div>
      {:else}
        <p class="body muted">Nenhum jogo tocando. O próximo que abrir já entra no volume certo.</p>
      {/if}
    </section>
  {/if}

  {#if snapshot && snapshot.recent.length > 0}
    <div class="st-section"><span class="label">Recentes</span></div>
    <div class="st-list">
      {#each snapshot.recent as game (game.game)}
        <GameRow
          game={game.game}
          title={game.title}
          meta={`${describeSource(game.source, true)} · ${describeWhen(game.lastSeenMs, Date.now())}`}
          gainDb={game.gainDb}
        />
      {/each}
    </div>
  {/if}

  <footer class="st-flyout__foot">
    <span class="caption muted">Referência <span class="readout ref">{formatLufs(snapshot?.referenceLufs ?? -21)}</span></span>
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
  .title-line {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .unit {
    font-size: 13px;
    margin-left: 4px;
  }
  .tune {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .empty p {
    margin: 0;
  }
  .empty p + p {
    margin-top: 2px;
  }
  .ref {
    color: var(--ink);
    font-size: 13px;
  }
</style>
