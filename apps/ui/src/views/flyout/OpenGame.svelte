<!-- O jogo aberto agora, no painel: o que o Stapes faz com ele, o volume dele e a proteção. -->
<script lang="ts">
  import type { Action } from "../../lib/actions";
  import Cover from "../../lib/components/Cover.svelte";
  import GameActions from "../../lib/components/GameActions.svelte";
  import GameVolume from "../../lib/components/GameVolume.svelte";
  import WayBack from "../../lib/components/WayBack.svelte";
  import { describeOpenGame } from "../../lib/format";
  import { openGame } from "../../lib/game";
  import { liveSound } from "../../lib/levels";
  import type { MeterFrame, SessionView, ToEngine } from "../../lib/protocol";
  import { GameTuning } from "../../lib/tuning.svelte";

  interface Props {
    session: SessionView;
    referenceLufs: number;
    meter: MeterFrame | null;
    /** O painel está na tela. */
    visible: boolean;
    send: (message: ToEngine) => void;
  }
  let { session, referenceLufs, meter, visible, send }: Props = $props();

  const tuning = new GameTuning(
    () => openGame(session),
    () => referenceLufs,
    (message) => send(message),
  );
  const game = $derived(tuning.game);

  let asking = $state<Action | null>(null);
  // Uma pergunta sem resposta não fica para quando o painel abrir de novo.
  $effect(() => {
    if (!visible) asking = null;
  });
</script>

<section class="st-now" aria-label={game.title}>
  <div class="st-now__body">
    <div class="st-now__top">
      <Cover game={game.game} title={game.title} art={game.art} />
      <div class="text">
        <div class="heading name">{game.title}</div>
        <div class="caption muted">
          {describeOpenGame(game, referenceLufs)}{#if tuning.wayBack !== null}.
            <WayBack {tuning} />
          {/if}
        </div>
      </div>
    </div>
    <GameVolume {tuning} live={liveSound(session, meter)} />
    <GameActions
      {game}
      {referenceLufs}
      actions={[game.ignored ? "protect" : "ignore"]}
      bind:asking
      onconfirm={(action) => send({ type: action, game: game.game })}
    />
  </div>
</section>

<style>
  .text {
    min-width: 0;
  }
  .name {
    font-stretch: 112%;
    letter-spacing: -0.01em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
