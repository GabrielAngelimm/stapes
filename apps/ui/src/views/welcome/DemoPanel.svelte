<!-- O painel do app, com um jogo e um motor de exemplo: dá para experimentar, e nada muda de verdade. -->
<script lang="ts">
  import { SampleEngine } from "../../lib/sample";
  import { EngineState } from "../../lib/state.svelte";
  import Flyout from "../flyout/Flyout.svelte";
  import { ANY_GAME, type Cast } from "./cast";

  interface Props {
    cast: Cast;
    referenceLufs: number;
    onopen: () => void;
  }
  let { cast, referenceLufs, onopen }: Props = $props();

  // svelte-ignore state_referenced_locally
  const { game, title, art } = cast.loud ?? ANY_GAME;
  // svelte-ignore state_referenced_locally
  const engine = new SampleEngine({
    games: [{ game, title, art, loudnessLufs: cast.loudnessLufs }],
    playing: game,
    referenceLufs,
  });
  const stapes = new EngineState(engine);
</script>

{#if stapes.snapshot}
  <Flyout
    snapshot={stapes.snapshot}
    meter={stapes.meter}
    visible
    send={(message) => engine.send(message)}
    {onopen}
  />
{/if}
