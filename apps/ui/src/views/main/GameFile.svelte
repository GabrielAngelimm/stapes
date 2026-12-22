<!--
  A ficha de um jogo: o volume dele, que se ajusta ali mesmo, e o que dá para fazer. Na borda de baixo fica o que
  quase nunca se usa: "Não é um jogo" e "Detalhes", com LUFS e dB, que sobe dali.
-->
<script lang="ts">
  import type { Action } from "../../lib/actions";
  import ActionSign from "../../lib/components/ActionSign.svelte";
  import Cover from "../../lib/components/Cover.svelte";
  import GameActions from "../../lib/components/GameActions.svelte";
  import GameVolume from "../../lib/components/GameVolume.svelte";
  import Icon from "../../lib/components/Icon.svelte";
  import WayBack from "../../lib/components/WayBack.svelte";
  import { NOT_A_GAME, UNMEASURED, describeWhen, explainVolume, formatTechnical } from "../../lib/format";
  import type { LibraryEntry } from "../../lib/game";
  import type { Sound } from "../../lib/levels";
  import type { ToEngine } from "../../lib/protocol";
  import { GameTuning } from "../../lib/tuning.svelte";

  interface Props {
    game: LibraryEntry;
    live: Sound | null;
    referenceLufs: number;
    /** Sem a arte larga, a capa vai em cima do título. */
    covered: boolean;
    /** Cada parte assenta logo depois da de cima, quando a ficha chega com a gaveta. */
    settling: boolean;
    send: (message: ToEngine) => void;
    onconfirm: (action: Action) => void;
  }
  let { game: known, live, referenceLufs, covered, settling, send, onconfirm }: Props = $props();

  const tuning = new GameTuning(
    () => known,
    () => referenceLufs,
    (message) => send(message),
  );
  const game = $derived(tuning.game);

  let asking = $state<Action | null>(null);
  const actions = $derived<Action[]>(game.isGame ? [game.ignored ? "protect" : "ignore", "remeasure"] : ["isAGame"]);

  const when = $derived.by(() => {
    if (known.playing) return "Tocando agora";
    if (known.lastSeenMs === null) return "Nunca aberto com o Stapes";
    return `Aberto ${describeWhen(known.lastSeenMs, Date.now())}`;
  });
  const explanation = $derived(explainVolume(game, referenceLufs));
</script>

{#snippet details()}
  <ActionSign action="details" /><span class="st-pad__name">Detalhes</span><Icon name="chevron" />
{/snippet}

<div class="scroll st-scroll" class:settling>
  <header class="who">
    {#if covered}<Cover game={game.game} title={game.title} art={game.art} large />{/if}
    <div class="names">
      <h2 class="t">{game.title}</h2>
      <div class="caption when">{when}</div>
    </div>
  </header>

  <!-- Medido ou não, cada coisa fica no mesmo lugar: medir de novo não puxa a tela para cima. -->
  <section class="card" aria-label="Volume deste jogo">
    {#if game.isGame}
      <GameVolume {tuning} {live} centered>
        <p class="caption muted st-lines">
          <span>{explanation[0]}</span>
          <span>
            {#if explanation[1] !== null}{explanation[1]}{:else}<WayBack {tuning} />{/if}
          </span>
        </p>
      </GameVolume>
    {:else}
      <div class="st-head">
        <p class="heading">{NOT_A_GAME}</p>
        <p class="caption muted st-lines">
          <span>Ele fica fora da sua biblioteca.</span><span>O Stapes não mexe no som dele.</span>
        </p>
      </div>
    {/if}
  </section>

  <div><GameActions {game} {referenceLufs} {actions} bind:asking {onconfirm} /></div>
</div>

{#if game.isGame}
  <footer class="foot" class:settling>
    <button class="st-pad st-pad--half" type="button" onclick={() => (asking = "notAGame")}>
      <ActionSign action="notAGame" /><span class="st-pad__name">{NOT_A_GAME}</span>
    </button>
    {#if game.loudnessLufs !== null}
      <details>
        <summary class="st-pad st-pad--half">{@render details()}</summary>
        <dl class="caption">
          <div><dt>Volume do jogo</dt><dd class="readout-sm">{formatTechnical(game.loudnessLufs, "LUFS")}</dd></div>
          <div><dt>Seu volume</dt><dd class="readout-sm">{formatTechnical(referenceLufs, "LUFS")}</dd></div>
          <div><dt>Mudança do Stapes</dt><dd class="readout-sm">{formatTechnical(game.gainDb, "dB")}</dd></div>
        </dl>
      </details>
    {:else}
      <button class="st-pad st-pad--half" type="button" aria-disabled="true">
        {@render details()}<span class="st-spoken">{UNMEASURED}</span>
      </button>
    {/if}
  </footer>
{/if}

<style>
  .scroll {
    /* A folga em volta do título e entre as partes. */
    --gap: var(--space-4);
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    padding: var(--gap) calc(var(--inset) - var(--scrollbar)) var(--space-2) var(--inset);
  }
  .scroll > * {
    flex: none;
  }
  /* A gaveta ou a capa chega primeiro, e depois cada parte, uma logo depois da de cima. */
  .settling {
    --wait: 0.12s;
  }
  .scroll.settling > * {
    animation: settle 0.4s var(--ease-settle) var(--wait) backwards;
  }
  .scroll.settling > :nth-child(2) {
    animation-delay: calc(var(--wait) + 0.05s);
  }
  .scroll.settling > :nth-child(3) {
    animation-delay: calc(var(--wait) + 0.1s);
  }
  /* Encostado na borda de baixo, este só aparece. */
  .foot.settling {
    animation: st-appear 0.4s var(--ease-settle) calc(var(--wait) + 0.1s) backwards;
  }
  @keyframes settle {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
  /* O logo da arte, o título, o volume e a explicação ficam no mesmo eixo. As ações são uma lista, e
     começam à esquerda. */
  .who,
  .card > .st-head {
    text-align: center;
  }
  /* Cabe um título de duas linhas, e o de uma fica no meio: a mesma folga até a arte e até o cartão,
     contada das letras (`text-box`), e não da linha. De um jogo para outro, o cartão e as teclas não saem
     do lugar. */
  .who {
    display: grid;
    gap: 14px;
    place-items: center;
    place-content: center;
    min-height: 68px;
  }
  .names {
    display: grid;
    gap: var(--space-1);
    justify-items: center;
    min-width: 0;
  }
  .t {
    font: 660 22px/26px var(--font-display);
    font-stretch: 116%;
    letter-spacing: -0.015em;
    overflow-wrap: anywhere;
    text-wrap: balance;
    text-box: trim-start cap alphabetic;
  }
  .when {
    text-box: trim-end cap alphabetic;
    color: color-mix(in oklab, var(--ink), var(--ink-muted) 35%);
  }
  .card {
    --behind: var(--surface-raised);
    padding: var(--space-4);
    border-radius: var(--radius-md);
    background: var(--surface-raised);
  }
  /* Numa janela baixa, as folgas encolhem para a ficha caber embaixo da arte inteira. */
  @media (height < 660px) {
    .scroll {
      --gap: var(--space-3);
    }
    .who {
      min-height: 46px;
    }
    .card {
      padding-block: var(--space-3);
    }
    .card :global(.game-volume) {
      gap: var(--space-3);
    }
    .scroll :global(.st-pad) {
      min-height: 0;
    }
  }

  /* Duas teclas iguais. Os detalhes abrem embaixo das duas, e a seta aponta para cima, que é para onde a
     borda vai. Antes de medir, não há detalhe para mostrar, e a tecla espera apagada no mesmo lugar. */
  .foot {
    flex: none;
    display: grid;
    grid-template-columns: 1fr 1fr;
    column-gap: var(--space-2);
    padding: var(--space-2) var(--inset);
    border-top: 1px solid var(--line);
  }
  details {
    display: contents;
  }
  details::details-content {
    grid-column: 1 / -1;
  }
  summary {
    list-style: none;
  }
  .foot :global(.st-ico) {
    transform: rotate(-90deg);
    transition: transform 0.28s var(--ease-settle);
  }
  summary:hover :global(.st-ico) {
    transform: translateY(-2px) rotate(-90deg);
  }
  details[open] summary :global(.st-ico) {
    transform: rotate(90deg);
  }
  details[open] summary:hover :global(.st-ico) {
    transform: translateY(2px) rotate(90deg);
  }
  /* Aberta, a tecla fica acesa. */
  details[open] :global(.bars) {
    stroke: var(--muff-ink);
  }
  details[open] dl > div {
    animation: settle 0.3s var(--ease-settle) backwards;
  }
  details[open] dl > div:nth-child(2) {
    animation-delay: 0.03s;
  }
  details[open] dl > div:nth-child(3) {
    animation-delay: 0.06s;
  }
  dl {
    display: grid;
    gap: 2px;
    padding: var(--space-2) 0 0;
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
