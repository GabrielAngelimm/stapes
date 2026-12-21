<!--
  O painel da bandeja: a tela que o jogador mais vê.
  Ordem fixa: cabeçalho com o estado, "Agora", "Recentes" e, embaixo, o que leva à janela principal.
-->
<script lang="ts">
  import GameRow from "../../lib/components/GameRow.svelte";
  import Icon from "../../lib/components/Icon.svelte";
  import LevelMeter from "../../lib/components/LevelMeter.svelte";
  import Mark from "../../lib/components/Mark.svelte";
  import StatusText from "../../lib/components/StatusText.svelte";
  import { describeStatus } from "../../lib/format";
  import { levelOf } from "../../lib/levels";
  import type { Place } from "../../lib/native";
  import type { MeterFrame, Snapshot, ToEngine } from "../../lib/protocol";
  import OpenGame from "./OpenGame.svelte";

  interface Props {
    snapshot: Snapshot;
    meter: MeterFrame | null;
    /** O painel está na tela. */
    visible: boolean;
    send: (message: ToEngine) => void;
    /** O jogador quer a janela principal, ou um lugar dela. */
    onopen: (place?: Place) => void;
  }
  let { snapshot, meter, visible, send, onopen }: Props = $props();

  const { sessions, recent, referenceLufs, steamGames } = $derived(snapshot);
  const session = $derived(sessions[0]);
  const status = $derived(describeStatus(session));
</script>

<div class="st-flyout" class:st-rise={visible} role="dialog" aria-label="Stapes">
  <header class="st-flyout__head">
    <Mark size={20} plate={status.tone === "on" ? "muff" : "ink"} />
    <span class="heading brand">Stapes</span>
    <StatusText {...status} />
  </header>

  <div class="st-section"><span class="label">Agora</span></div>
  {#if session}
    {#key session.game}
      <OpenGame {session} {referenceLufs} {meter} {visible} {send} />
    {/key}
  {:else}
    <section class="st-now">
      <div class="st-now__body">
        {#if steamGames === 0}
          <!-- Sem a Steam, o Stapes não sabe quais programas são jogos: melhor dizer do que parecer ligado. -->
          <div>
            <p class="heading">Nenhum jogo da Steam neste PC</p>
            <p class="caption muted">Por enquanto, o Stapes só protege jogos da Steam.</p>
          </div>
        {:else}
          <div>
            <p class="heading">Nenhum jogo para proteger agora</p>
            <p class="caption muted">O próximo que abrir já entra protegido.</p>
          </div>
          <!-- O mesmo medidor, parado: o entalhe já mostra até onde o próximo jogo vai. -->
          <LevelMeter sound={null} {referenceLufs} large labelled />
        {/if}
      </div>
    </section>
  {/if}

  {#if recent.length > 0}
    <div class="st-section"><span class="label">Recentes</span></div>
    <div class="st-list">
      {#each recent as game (game.game)}
        <GameRow {game} onopen={() => onopen({ type: "game", game: game.game })} />
      {/each}
    </div>
  {/if}

  <footer class="st-flyout__foot">
    <button class="st-btn st-btn--sm" type="button" onclick={() => onopen({ type: "volume" })}>
      <Icon name="headphones" />Seu volume <span class="readout-sm">{levelOf(referenceLufs)}</span>
    </button>
    <button class="st-btn st-btn--sm" type="button" onclick={() => onopen()}><Icon name="open" />Abrir o Stapes</button>
  </footer>
</div>

<style>
  .brand {
    flex: 1;
    font-stretch: 112%;
  }
</style>
