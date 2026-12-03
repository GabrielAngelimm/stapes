// A ponte entre a interface e o motor.
// As telas só conhecem `EngineLink`: no app, `PipeEngine` fala com o motor pelo IPC;
// no navegador, durante o desenvolvimento, `SampleEngine` usa dados de exemplo.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import {
  PROTOCOL_VERSION,
  type Library,
  type MeterFrame,
  type SessionView,
  type Snapshot,
  type ToEngine,
  type ToUi,
} from "./protocol";
import { sampleLibrary, sampleMeter, sampleSnapshot } from "./sample";

/** O que o motor só envia enquanto alguma janela acompanha, porque dá trabalho. */
export type WatchSubject = "meters" | "library";

export interface EngineHandlers {
  snapshot: (snapshot: Snapshot) => void;
  /** Só chega a quem acompanha `meters`. */
  meter?: (frame: MeterFrame) => void;
  /** Só chega a quem acompanha `library`. */
  library?: (library: Library) => void;
  /** A versão do motor, que chega no hello. */
  hello?: (engineVersion: string) => void;
}

export interface EngineLink {
  /** Começa a receber o estado do motor. Devolve a função que para. */
  connect(handlers: EngineHandlers): () => void;
  send(message: ToEngine): void;
  /** Começa ou para de acompanhar algo. Uma janela que fecha para sozinha. */
  watch(subject: WatchSubject, enabled: boolean): void;
  /** Avisa quando o jogador clicou no ícone da bandeja. Devolve a função que para. */
  onShowPanel(callback: () => void): () => void;
  /** Avisa quando um jogo abriu o áudio e o Stapes ajustou o volume. Devolve a função que para. */
  onGameOpened(callback: (session: SessionView) => void): () => void;
}

/** O motor de verdade, pelos pipes que a parte Rust da interface repassa como eventos. */
export class PipeEngine implements EngineLink {
  #showCallbacks = new Set<() => void>();
  #openedCallbacks = new Set<(session: SessionView) => void>();
  // Ouve o motor durante toda a vida da janela (a interface só existe enquanto é usada).
  #listening = listen<string>("engine", (event) => {
    const message = JSON.parse(event.payload) as ToUi;
    if (message.type === "showPanel") this.#showCallbacks.forEach((callback) => callback());
    if (message.type === "gameOpened") this.#openedCallbacks.forEach((callback) => callback(message));
    this.#dispatch?.(message);
  });
  #dispatch: ((message: ToUi) => void) | null = null;

  connect(handlers: EngineHandlers): () => void {
    this.#dispatch = (message) => {
      if (message.type === "snapshot") handlers.snapshot(message);
      else if (message.type === "meter") handlers.meter?.(message);
      else if (message.type === "library") handlers.library?.(message);
      else if (message.type === "hello") handlers.hello?.(message.engineVersion);
    };
    // O motor responde ao hello com o estado completo: só pergunta quando já está ouvindo.
    void this.#listening.then(() => this.send({ type: "hello", protocol: PROTOCOL_VERSION }));
    return () => {
      this.#dispatch = null;
    };
  }

  send(message: ToEngine): void {
    this.#ask("send_to_engine", { message: JSON.stringify(message) });
  }

  watch(subject: WatchSubject, enabled: boolean): void {
    this.#ask("watch", { subject, enabled });
  }

  /** Espera a janela estar ouvindo: a resposta de um pedido feito antes disso se perderia. */
  #ask(command: string, args: Record<string, unknown>): void {
    void this.#listening
      .then(() => invoke(command, args))
      .catch((error: unknown) => {
        console.warn("Stapes: comando não entregue ao motor", error);
      });
  }

  onShowPanel(callback: () => void): () => void {
    this.#showCallbacks.add(callback);
    return () => this.#showCallbacks.delete(callback);
  }

  /** Inclui o aviso que chegou enquanto esta janela ainda carregava (foi ele que a criou). */
  onGameOpened(callback: (session: SessionView) => void): () => void {
    this.#openedCallbacks.add(callback);
    void this.#listening
      .then(() => invoke<string | null>("take_latest_notice"))
      .then((line) => {
        const message = line ? (JSON.parse(line) as ToUi) : null;
        if (message?.type === "gameOpened" && this.#openedCallbacks.has(callback)) callback(message);
      });
    return () => this.#openedCallbacks.delete(callback);
  }
}

/** Motor de mentira para desenvolver as telas no navegador. */
export class SampleEngine implements EngineLink {
  #withoutSteam = new URLSearchParams(location.search).has("sem-steam");
  #snapshot = sampleSnapshot(Date.now(), this.#withoutSteam);
  #library = sampleLibrary(Date.now(), this.#withoutSteam);
  #handlers: EngineHandlers | null = null;

  connect(handlers: EngineHandlers): () => void {
    this.#handlers = handlers;
    handlers.hello?.("0.1.0");
    handlers.snapshot(this.#snapshot);
    const timer = setInterval(() => {
      const session = this.#snapshot.sessions[0];
      if (session) handlers.meter?.(sampleMeter(session.id, session.gainDb, performance.now()));
    }, 66);
    return () => {
      clearInterval(timer);
      this.#handlers = null;
    };
  }

  watch(subject: WatchSubject, enabled: boolean): void {
    if (subject === "library" && enabled) setTimeout(() => this.#handlers?.library?.(this.#library), 120);
  }

  send(message: ToEngine): void {
    if (message.type === "ignore" || message.type === "unignore" || message.type === "remeasure") {
      this.#library = {
        games: this.#library.games.map((g) => {
          if (g.game !== message.game) return g;
          if (message.type === "remeasure") return { ...g, loudnessLufs: null, gainDb: null, source: { kind: "unknown" } };
          return { ...g, ignored: message.type === "ignore" };
        }),
      };
      this.#handlers?.library?.(this.#library);
    }
    const settings = this.#snapshot.settings;
    const changed =
      message.type === "setMode"
        ? { ...settings, mode: message.mode }
        : message.type === "setBlindShield"
          ? { ...settings, blindShieldDb: message.db }
          : message.type === "setLaunchNotice"
            ? { ...settings, launchNotice: message.enabled }
            : message.type === "setStartWithWindows"
              ? { ...settings, startWithWindows: message.enabled }
              : null;
    if (changed || message.type === "setReference") {
      this.#snapshot = {
        ...this.#snapshot,
        settings: changed ?? settings,
        referenceLufs: message.type === "setReference" ? message.lufs : this.#snapshot.referenceLufs,
      };
      this.#handlers?.snapshot(this.#snapshot);
    }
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

  /** No navegador, mostra o aviso do jogo de exemplo logo depois de abrir. */
  onGameOpened(callback: (session: SessionView) => void): () => void {
    const session = this.#snapshot.sessions[0];
    const timer = setTimeout(() => session && callback(session), 300);
    return () => clearTimeout(timer);
  }
}
