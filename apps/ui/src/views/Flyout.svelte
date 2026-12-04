<!--
  O painel da bandeja: a tela que o jogador mais vê.
  Ordem fixa: cabeçalho com estado, "Agora", "Recentes", rodapé com o volume do jogador.
-->
<script lang="ts">
  import { invoke, isTauri } from "@tauri-apps/api/core";

  import GameRow from "../lib/components/GameRow.svelte";
  import GameVolumeStep from "../lib/components/GameVolumeStep.svelte";
  import Icon from "../lib/components/Icon.svelte";
  import Cover from "../lib/components/Cover.svelte";
  import LevelMeter from "../lib/components/LevelMeter.svelte";
  import MeasureProgress from "../lib/components/MeasureProgress.svelte";
  import Mark from "../lib/components/Mark.svelte";
  import NeverLower from "../lib/components/NeverLower.svelte";
  import StatusText from "../lib/components/StatusText.svelte";
  import VolumeReadout from "../lib/components/VolumeReadout.svelte";
  import type { EngineLink } from "../lib/engine";
  import { describeSession, describeState, formatLevel } from "../lib/format";
  import { DEFAULT_REFERENCE, gameVolume, sessionLevels } from "../lib/levels";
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
  const volume = $derived(now && gameVolume(now));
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
      <div class="st-now__body">
        <div class="st-now__top">
          <Cover game={now.game} title={now.title} art={now.art} large />
          <div class="text">
            <div class="heading title-line">{now.title}</div>
            <div class="caption muted">{describeSession(now, referenceLufs)}</div>
            {#if volume}<VolumeReadout {volume} large />{/if}
          </div>
        </div>
        <LevelMeter {...sessionLevels(now, meter)} {referenceLufs} large labelled />
        {#if now.state.kind === "measuring"}
          <MeasureProgress {...now.state} />
        {:else if now.loudnessLufs !== null && now.state.kind !== "ignored"}
          <div class="tune">
            <span>Volume deste jogo</span>
            <GameVolumeStep
              title={now.title}
              loudnessLufs={now.loudnessLufs}
              adjustmentDb={now.adjustmentDb}
              {referenceLufs}
              onchange={(db) => engine.send({ type: "setAdjustment", game: now.game, db })}
            />
          </div>
        {/if}
      </div>
      {#key now.game}
        <NeverLower
          loudnessLufs={now.loudnessLufs}
          {referenceLufs}
          ignored={now.state.kind === "ignored"}
          playing
          brief
          onchange={(ignored) => engine.send({ type: ignored ? "ignore" : "protect", game: now.game })}
        />
      {/key}
    </section>
  {:else}
    <section class="st-now">
      <div class="st-now__body">
        {#if snapshot && snapshot.steamGames === 0}
          <!-- Sem a Steam, o Stapes não sabe quais programas são jogos: melhor dizer do que parecer ligado. -->
          <div class="text">
            <p class="heading">Nenhum jogo da Steam neste PC</p>
            <p class="caption muted">Por enquanto, o Stapes protege os jogos instalados pela Steam.</p>
          </div>
        {:else}
          <div class="text">
            <p class="heading">Nenhum jogo para proteger agora</p>
            <p class="caption muted">O próximo que abrir já entra protegido.</p>
          </div>
          <!-- O mesmo medidor, parado: o entalhe já mostra até onde o próximo jogo vai. -->
          <LevelMeter inputLufs={-Infinity} outputLufs={-Infinity} {referenceLufs} large labelled />
        {/if}
      </div>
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
    <span class="caption muted">Seu volume <span class="readout ref">{formatLevel(referenceLufs)}</span></span>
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
  .text :global(.st-volume) {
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
  .ref {
    color: var(--ink);
    font-size: 13px;
  }
</style>
