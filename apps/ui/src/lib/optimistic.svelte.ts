// Uma escolha que o motor guarda. A tela muda na mão do jogador, sem esperar ele gravar e responder; se algo
// der errado lá, o valor guardado volta a valer.

/** Por quanto tempo vale a escolha do jogador, sem olhar o que o motor diz. */
const TRUST_MS = 1500;

export class Optimistic<T> {
  readonly #stored: () => T;
  #chosen = $state.raw<{ value: T; held: boolean } | null>(null);
  #expires: ReturnType<typeof setTimeout> | undefined;

  constructor(stored: () => T) {
    this.#stored = stored;
  }

  get current(): T {
    return this.#chosen ? this.#chosen.value : this.#stored();
  }

  /** Vale a escolha do jogador, e não o que o motor guarda. */
  get pending(): boolean {
    return this.#chosen !== null;
  }

  /** O jogador ainda está arrastando. */
  get held(): boolean {
    return this.#chosen?.held ?? false;
  }

  /** Ele está arrastando: o valor fica na mão dele até soltar, sem prazo. */
  hold(value: T): void {
    clearTimeout(this.#expires);
    this.#chosen = { value, held: true };
  }

  /** Ele escolheu. Vários cliques seguidos contam a partir do último. */
  choose(value: T): void {
    clearTimeout(this.#expires);
    this.#chosen = { value, held: false };
    this.#expires = setTimeout(() => this.release(), TRUST_MS);
  }

  /** Volta a valer o que o motor guarda. */
  release(): void {
    clearTimeout(this.#expires);
    this.#chosen = null;
  }
}
