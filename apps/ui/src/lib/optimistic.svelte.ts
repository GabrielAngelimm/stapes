// Um ajuste que o motor guarda. A tela muda no clique, sem esperar ele gravar e responder; se algo
// der errado lá, o valor guardado volta a valer.

/** Por quanto tempo vale a escolha do jogador, sem olhar o que o motor diz. */
const TRUST_MS = 1500;

export class Optimistic<T> {
  readonly #stored: () => T;
  #chosen = $state.raw<{ value: T } | null>(null);
  #expires: ReturnType<typeof setTimeout> | undefined;

  constructor(stored: () => T) {
    this.#stored = stored;
  }

  get current(): T {
    return this.#chosen ? this.#chosen.value : this.#stored();
  }

  /** O jogador escolheu. Vários cliques seguidos contam a partir do último. */
  choose(value: T): void {
    this.#chosen = { value };
    clearTimeout(this.#expires);
    this.#expires = setTimeout(() => (this.#chosen = null), TRUST_MS);
  }
}
