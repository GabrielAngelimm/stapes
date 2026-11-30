// A ponte entre a interface e o motor.
// As telas só conhecem `EngineLink`: no app, `PipeEngine` fala com o motor pelo IPC;
// no navegador, durante o desenvolvimento, `SampleEngine` usa dados de exemplo.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import { PROTOCOL_VERSION, type MeterFrame, type Snapshot, type ToEngine, type ToUi } from "./protocol";
import { sampleMeter, sampleSnapshot } from "./sample";

export interface EngineHandlers {
  snapshot: (snapshot: Snapshot) => void;
  meter: (frame: MeterFrame) => void;
}

export interface EngineLink {
  /** Começa a receber o estado do motor. Devolve a função que para. */
  connect(handlers: EngineHandlers): () => void;
  send(message: ToEngine): void;
  /** Avisa quando o jogador clicou no ícone da bandeja. Devolve a função que para. */
  onShowPanel(callback: () => void): () => void;
}

/** O motor de verdade, pelos pipes que a parte Rust da interface repassa como eventos. */
export class PipeEngine implements EngineLink {
  #showCallbacks = new Set<() => void>();
  #listening = listen<string>("engine", (event) => {
    const message = JSON.parse(event.payload) as ToUi;
    if (message.type === "showPanel") this.#showCallbacks.forEach((callback) => callback());
    this.#dispatch?.(message);
  });
  #dispatch: ((message: ToUi) => void) | null = null;

  connect(handlers: EngineHandlers): () => void {
    this.#dispatch = (message) => {
      if (message.type === "snapshot") handlers.snapshot(message);
      else if (message.type === "meter") handlers.meter(message);
    };
    this.send({ type: "hello", protocol: PROTOCOL_VERSION });
    return () => {
      this.#dispatch = null;
    };
  }

  send(message: ToEngine): void {
    invoke("send_to_engine", { message: JSON.stringify(message) }).catch((error: unknown) => {
      console.warn("Stapes: comando não entregue ao motor", error);
    });
  }

  onShowPanel(callback: () => void): () => void {
    this.#showCallbacks.add(callback);
    return () => this.#showCallbacks.delete(callback);
  }

  /** Para de ouvir o motor (a interface vai fechar). */
  async close(): Promise<void> {
    (await this.#listening)();
  }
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

  onShowPanel(): () => void {
    return () => {};
  }
}
