import { describe, expect, it } from "vitest";

import { strayClicks } from "./clicks";

describe("strayClicks", () => {
  it("o segundo clique em outra coisa sobrou do primeiro", () => {
    const isStray = strayClicks();
    expect(isStray(1, "Não é um jogo")).toBe(false);
    expect(isStray(2, "Tirar")).toBe(true);
    expect(isStray(3, "Tirar")).toBe(true);
  });

  it("vários cliques seguidos na mesma tecla valem todos", () => {
    const isStray = strayClicks();
    expect([1, 2, 3, 4].map((count) => isStray(count, "Mais alto"))).toEqual([false, false, false, false]);
  });

  it("uma tecla apertada pelo teclado, sem contar cliques, sempre vale", () => {
    const isStray = strayClicks();
    expect(isStray(1, "Não é um jogo")).toBe(false);
    expect(isStray(0, "Tirar")).toBe(false);
    expect(isStray(1, "Cancelar")).toBe(false);
  });
});
