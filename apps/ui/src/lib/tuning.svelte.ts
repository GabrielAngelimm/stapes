// Os dois volumes que o jogador escolhe: o dele e o de um jogo. As telas acompanham a mão dele, e o motor só
// ouve quando ele solta.

import { withAdjustment, type Game } from "./game";
import { YOUR_VOLUME, automaticLevel, clampTo, isMeasured, levelOf, standingOf, toLufs } from "./levels";
import { Optimistic } from "./optimistic.svelte";
import type { ToEngine } from "./protocol";

type Send = (message: ToEngine) => void;

/** "Seu volume", no número de 0 a 100 que o jogador vê. */
export class YourVolume {
  readonly #reference: Optimistic<number>;
  readonly #send: Send;
  readonly level = $derived.by(() => clampTo(YOUR_VOLUME, levelOf(this.#reference.current)));
  readonly lufs = $derived.by(() => toLufs(this.level));

  constructor(referenceLufs: () => number, send: Send) {
    this.#reference = new Optimistic(referenceLufs);
    this.#send = send;
  }

  /** O jogador está arrastando. */
  get held(): boolean {
    return this.#reference.held;
  }

  hold(level: number): void {
    this.#reference.hold(toLufs(level));
  }

  choose(level: number): void {
    const lufs = toLufs(level);
    this.#reference.choose(lufs);
    this.#send({ type: "setReference", lufs });
  }

  release(): void {
    this.#reference.release();
  }
}

/** O volume de um jogo só, que o jogador ajusta em cima do que o Stapes faz sozinho. */
export class GameTuning {
  readonly #known: () => Game;
  readonly #reference: () => number;
  readonly #send: Send;
  readonly #adjustment: Optimistic<number>;
  /** O jogo como o jogador o deixou, mesmo antes de o motor confirmar. */
  readonly game: Game = $derived.by(() => {
    const game = this.#known();
    return this.#adjustment.pending ? withAdjustment(game, this.#adjustment.current, this.referenceLufs) : game;
  });
  /** O número em que o jogo tocaria sem o ajuste, ou `null` se o ajuste não muda nada. */
  readonly wayBack: number | null = $derived.by(() => {
    const { game, referenceLufs } = this;
    const adjusted = !game.ignored && isMeasured(game) && standingOf(game, referenceLufs) === "adjusted";
    return adjusted ? automaticLevel(game.loudnessLufs, referenceLufs) : null;
  });

  constructor(known: () => Game, referenceLufs: () => number, send: Send) {
    this.#known = known;
    this.#reference = referenceLufs;
    this.#send = send;
    this.#adjustment = new Optimistic(() => known().adjustmentDb);
  }

  /** "Seu volume", a partir do qual o ajuste conta. */
  get referenceLufs(): number {
    return this.#reference();
  }

  /** O jogador está arrastando. */
  get held(): boolean {
    return this.#adjustment.held;
  }

  hold(adjustmentDb: number): void {
    this.#adjustment.hold(adjustmentDb);
  }

  choose(adjustmentDb: number): void {
    this.#adjustment.choose(adjustmentDb);
    this.#send({ type: "setAdjustment", game: this.#known().game, db: adjustmentDb });
  }

  release(): void {
    this.#adjustment.release();
  }
}
