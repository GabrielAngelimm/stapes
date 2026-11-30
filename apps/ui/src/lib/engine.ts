// A ponte entre a interface e o motor.
// As telas só conhecem `EngineLink`: no app, ela fala com o motor pelo IPC;
// no navegador, durante o desenvolvimento, usa dados de exemplo.

import type { MeterFrame, Snapshot, ToEngine } from "./protocol";
import { sampleMeter, sampleSnapshot } from "./sample";

export interface EngineHandlers {
  snapshot: (snapshot: Snapshot) => void;
  meter: (frame: MeterFrame) => void;
}

export interface EngineLink {
  /** Começa a receber o estado do motor. Devolve a função que para. */
  connect(handlers: EngineHandlers): () => void;
  send(message: ToEngine): void;
}

/** Motor de mentira para desenvolver as telas no navegador. */
export class SampleEngine implements EngineLink {
  #snapshot = sampleSnapshot(Date.now());
  #handlers: EngineHandlers | null = null;

  connect(handlers: EngineHandlers): () => void {
    this.#handlers = handlers;
    handlers.snapshot(this.#snapshot);
    const timer = setInterval(() => {
      const session = this.#snapshot.sessions[0];
      if (session) handlers.meter(sampleMeter(session.id, session.gainDb, performance.now()));
    }, 66);
    return () => {
      clearInterval(timer);
      this.#handlers = null;
    };
  }

  send(message: ToEngine): void {
    if (message.type === "setAdjustment") {
      this.#snapshot = {
        ...this.#snapshot,
        sessions: this.#snapshot.sessions.map((s) =>
          s.game === message.game
            ? { ...s, gainDb: Math.min(0, -8.6 + message.db), adjustmentDb: message.db, source: { kind: "adjusted" } }
            : s,
        ),
      };
      this.#handlers?.snapshot(this.#snapshot);
    }
  }
}
