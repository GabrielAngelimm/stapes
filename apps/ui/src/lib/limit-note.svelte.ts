// O aviso de que o volume de um jogo não vai além. Ele só aparece para quem tenta, acende de novo a cada
// tentativa e some um tempo depois da última.

import type { Limit } from "./levels";

/** Quanto ele fica depois da última tentativa: dá para ler as duas linhas sem pressa. */
export const NOTE_MS = 4500;

export class LimitNote {
  /** O motivo, enquanto está na tela. `attempt` muda a cada tentativa. */
  #shown = $state.raw<{ why: Limit; attempt: number } | null>(null);
  #leaving: ReturnType<typeof setTimeout> | undefined;

  get shown(): { why: Limit; attempt: number } | null {
    return this.#shown;
  }

  /** O jogador tentou ir além. O aviso fica enquanto ele insiste. */
  light(why: Limit): void {
    clearTimeout(this.#leaving);
    this.#shown = { why, attempt: (this.#shown?.attempt ?? 0) + 1 };
  }

  /** Ele parou de tentar: o aviso ainda fica o tempo de ler. */
  leaveSoon(): void {
    clearTimeout(this.#leaving);
    this.#leaving = setTimeout(() => this.clear(), NOTE_MS);
  }

  clear(): void {
    clearTimeout(this.#leaving);
    this.#shown = null;
  }
}
