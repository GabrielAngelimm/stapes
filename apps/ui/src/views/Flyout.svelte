<!--
  O painel da bandeja: a tela que o jogador mais vê.
  Ordem fixa: cabeçalho com estado, "Agora", "Recentes", rodapé com o volume do jogador.
-->
<script lang="ts">
  import { invoke, isTauri } from "@tauri-apps/api/core";

  import GameRow from "../lib/components/GameRow.svelte";
  import GameActions from "../lib/components/GameActions.svelte";
  import GameVolume from "../lib/components/GameVolume.svelte";
  import Icon from "../lib/components/Icon.svelte";
  import Cover from "../lib/components/Cover.svelte";
  import LevelMeter from "../lib/components/LevelMeter.svelte";
  import Mark from "../lib/components/Mark.svelte";
  import StatusText from "../lib/components/StatusText.svelte";
  import type { EngineLink } from "../lib/engine";
  import { LIMITS, describeSession, describeState, formatAutomatic, formatLevel } from "../lib/format";
  import { DEFAULT_REFERENCE, isAdjusted, sessionLevels, type Limit } from "../lib/levels";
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
  /** Por que o volume não vai além, no lugar do estado enquanto quem usa tenta. */
  let limit = $state<Limit | null>(null);
  const ignored = $derived(now?.state.kind === "ignored");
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
      {#key now.game}
        <div class="st-now__body">
          <div class="st-now__top">
            <Cover game={now.game} title={now.title} art={now.art} />
            <div class="text">
              <div class="heading title-line">{now.title}</div>
              <div class="caption" class:muted={!limit} aria-live="polite">
                {limit ? LIMITS[limit][0] : describeSession(now, referenceLufs)}{#if !limit && now.loudnessLufs !== null && !ignored && isAdjusted(now, referenceLufs)}.
                  <button class="st-link" type="button" onclick={() => engine.send({ type: "setAdjustment", game: now.game, db: 0 })}>Voltar para {formatAutomatic(now.loudnessLufs, referenceLufs)}</button>
                {/if}
              </div>
            </div>
          </div>
          <GameVolume
            title={now.title}
            loudnessLufs={now.loudnessLufs}
            gainDb={now.gainDb}
            adjustmentDb={now.adjustmentDb}
            {referenceLufs}
            {ignored}
            measuring={now.state.kind === "measuring" ? now.state : null}
            live={sessionLevels(now, meter)}
            bind:limit
            onchange={(db) => engine.send({ type: "setAdjustment", game: now.game, db })}
          />
          <GameActions
            loudnessLufs={now.loudnessLufs}
            adjustmentDb={now.adjustmentDb}
            {referenceLufs}
            {ignored}
            playing
            onignore={(never) => engine.send({ type: never ? "ignore" : "protect", game: now.game })}
          />
        </div>
      {/key}
    </section>
  {:else}
    <section class="st-now">
      <div class="st-now__body">
        {#if snapshot && snapshot.steamGames === 0}
          <!-- Sem a Steam, o Stapes não sabe quais programas são jogos: melhor dizer do que parecer ligado. -->
          <div class="text">
            <p class="heading">Nenhum jogo da Steam neste PC</p>
            <p class="caption muted">Por enquanto, o Stapes só protege jogos da Steam.</p>
          </div>
        {:else}
          <div class="text">
            <p class="heading">Nenhum jogo para proteger agora</p>
            <p class="caption muted">O próximo que abrir já entra protegido.</p>
          </div>
          <!-- O mesmo medidor, parado: o entalhe já mostra até onde o próximo jogo vai. -->
          <LevelMeter inputLufs={null} outputLufs={null} {referenceLufs} large labelled />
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
    <button class="st-btn st-btn--sm" type="button" onclick={openMain}><Icon name="open" />Abrir o Stapes</button>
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
  .ref {
    color: var(--ink);
    font-size: 13px;
  }
</style>
