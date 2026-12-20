// O que o motor disse por último. Cada janela tem o seu, e as telas só leem dele.

import type { EngineHandlers, EngineLink } from "./engine";
import type { LibraryGame, MeterFrame, Snapshot } from "./protocol";

/** Quanto uma janela espera pelo motor antes de aparecer mesmo assim. */
const LATE_AFTER_MS = 300;

/** O que uma janela faz na hora, além de mostrar o estado. */
type Listeners = Pick<EngineHandlers, "snapshot" | "showPanel" | "gameOpened">;

export class EngineState {
  readonly #engine: EngineLink;
  // O motor sempre manda tudo de novo, e nada aqui muda por dentro.
  snapshot = $state.raw<Snapshot | null>(null);
  /** A biblioteca, ou `null` até ela chegar. */
  games = $state.raw<LibraryGame[] | null>(null);
  /** O som de agora do jogo aberto. */
  meter = $state.raw<MeterFrame | null>(null);
  version = $state<string | null>(null);
  /** O motor é de outra versão do Stapes, e esta interface não entende o que ele diz. */
  outdated = $state(false);
  /** O motor está demorando. */
  late = $state(false);

  /** Só dentro de um componente: ao sair da tela, para de ouvir. Cada `listener` ouve antes de as telas mudarem. */
  constructor(engine: EngineLink, listeners: Listeners = {}) {
    this.#engine = engine;
    $effect(() => {
      const timer = setTimeout(() => (this.late = true), LATE_AFTER_MS);
      const disconnect = engine.connect({
        ...listeners,
        hello: (version, understood) => {
          this.version = version;
          this.outdated = !understood;
          // O que o motor anterior disse não vale mais.
          if (!understood) this.snapshot = this.games = null;
        },
        snapshot: (snapshot) => {
          listeners.snapshot?.(snapshot);
          this.snapshot = snapshot;
        },
        library: ({ games }) => (this.games = games),
        meter: (frame) => (this.meter = frame),
      });
      return () => {
        clearTimeout(timer);
        disconnect();
      };
    });
  }

  /** O motor só mede o som ao vivo enquanto alguém o vê. Ao voltar, a tela não mostra o de antes. */
  watchSound(seen: boolean): void {
    this.#engine.watch("meters", seen);
    if (!seen) this.meter = null;
  }
}
