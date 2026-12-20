// A ponte entre a interface e o motor. As telas só conhecem `EngineLink`: no app, `PipeEngine` fala com o motor
// de verdade; na apresentação e no navegador, `SampleEngine` (`sample.ts`) responde no lugar dele.

import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import {
  PROTOCOL_VERSION,
  type Library,
  type MeterFrame,
  type SessionView,
  type Snapshot,
  type ToEngine,
  type ToUi,
} from "./protocol";

/** O que o motor só envia enquanto alguma janela acompanha, porque dá trabalho. */
export type WatchSubject = "meters" | "library";

/** O que uma janela quer ouvir. */
export interface EngineHandlers {
  /** O motor se apresenta, antes de tudo. Se ele é de outra versão (`understood` falso), não diz mais nada. */
  hello?: (engineVersion: string, understood: boolean) => void;
  snapshot?: (snapshot: Snapshot) => void;
  /** Só chega a quem acompanha `meters`. */
  meter?: (frame: MeterFrame) => void;
  /** Só chega a quem acompanha `library`. */
  library?: (library: Library) => void;
  /** O jogador clicou no ícone da bandeja. */
  showPanel?: () => void;
  /** Um jogo abriu o áudio, e o Stapes ajustou o volume dele. */
  gameOpened?: (session: SessionView) => void;
}

export interface EngineLink {
  /** Começa a ouvir o motor, que responde com o estado completo. Devolve a função que para. */
  connect(handlers: EngineHandlers): () => void;
  send(message: ToEngine): void;
  /** Começa ou para de acompanhar algo. Uma janela que fecha para sozinha. */
  watch(subject: WatchSubject, enabled: boolean): void;
}

/** O motor de verdade, pelos pipes que a parte nativa da interface repassa como eventos. */
export class PipeEngine implements EngineLink {
  #handlers: EngineHandlers = {};
  // Durante toda a vida da janela. Só o que é para ela: o `listen` geral também receberia o que vai para as outras.
  readonly #listening = getCurrentWebviewWindow().listen<ToUi>("engine", ({ payload }) => this.#receive(payload));

  connect(handlers: EngineHandlers): () => void {
    this.#handlers = handlers;
    this.send({ type: "hello", protocol: PROTOCOL_VERSION });
    if (handlers.gameOpened) void this.#takeNotice();
    return () => {
      this.#handlers = {};
    };
  }

  send(message: ToEngine): void {
    void this.#ask("send_to_engine", { command: message });
  }

  watch(subject: WatchSubject, enabled: boolean): void {
    void this.#ask("watch", { subject, enabled });
  }

  #receive(message: ToUi): void {
    const handlers = this.#handlers;
    switch (message.type) {
      case "hello":
        handlers.hello?.(message.engineVersion, message.protocol === PROTOCOL_VERSION);
        break;
      case "snapshot":
        handlers.snapshot?.(message);
        break;
      case "meter":
        handlers.meter?.(message);
        break;
      case "library":
        handlers.library?.(message);
        break;
      case "showPanel":
        handlers.showPanel?.();
        break;
      case "gameOpened":
        handlers.gameOpened?.(message);
        break;
    }
  }

  /** O aviso que chegou enquanto esta janela carregava: foi ele que a criou. */
  async #takeNotice(): Promise<void> {
    const session = await this.#ask<SessionView | null>("take_latest_notice");
    if (session) this.#handlers.gameOpened?.(session);
  }

  /** Espera a janela estar ouvindo: a resposta de um pedido feito antes disso se perderia. */
  async #ask<Answer>(command: string, args?: Record<string, unknown>): Promise<Answer | null> {
    try {
      await this.#listening;
      return await invoke<Answer>(command, args);
    } catch (error) {
      console.warn("Stapes: o motor não recebeu um pedido", error);
      return null;
    }
  }
}
