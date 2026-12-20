<!-- A janela do aviso de abertura: mostra por alguns segundos o jogo que acabou de abrir, sem tirar o foco dele. -->
<script lang="ts">
  import type { EngineLink } from "../lib/engine";
  import { hideWindow } from "../lib/native";
  import type { SessionView } from "../lib/protocol";
  import { EngineState } from "../lib/state.svelte";
  import Notice from "../views/Notice.svelte";
  import Popup from "./Popup.svelte";

  let { engine }: { engine: EngineLink } = $props();

  const SHOWN_FOR_MS = 4000;
  /** Quanto antes de sumir ele começa a sair. */
  const LEAVE_MS = 160;

  let session = $state.raw<SessionView | null>(null);
  let leaving = $state(false);
  // svelte-ignore state_referenced_locally
  const stapes = new EngineState(engine, {
    gameOpened(opened) {
      session = opened;
      leaving = false;
    },
  });
  /** Espera pelo volume do jogador: sem ele, o entalhe do medidor ficaria no lugar errado. */
  const notice = $derived(session && stapes.snapshot && { session, referenceLufs: stapes.snapshot.referenceLufs });

  // Outro jogo no meio do caminho recomeça a contagem.
  $effect(() => {
    if (!session) return;
    const timers = [
      setTimeout(() => (leaving = true), SHOWN_FOR_MS - LEAVE_MS),
      setTimeout(() => {
        session = null;
        hideWindow();
      }, SHOWN_FOR_MS),
    ];
    return () => timers.forEach(clearTimeout);
  });
</script>

<Popup shown={notice !== null}>
  {#if notice}
    {#key notice.session.id}
      <Notice {...notice} {leaving} />
    {/key}
  {/if}
</Popup>
