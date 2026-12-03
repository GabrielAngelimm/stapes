import { describe, expect, it } from "vitest";

import { ADJUSTMENT, clampTo, isCut, sessionLevels } from "./levels";
import type { SessionView } from "./protocol";

const session: SessionView = {
  id: 2,
  game: "steam:1",
  title: "Jogo",
  state: { kind: "protecting" },
  gainDb: -4,
  adjustmentDb: 0,
  loudnessLufs: -17,
  source: { kind: "measured" },
};

describe("isCut", () => {
  it("só conta o corte que o mostrador mostra", () => {
    expect(isCut(-0.1)).toBe(true);
    expect(isCut(-0.04)).toBe(false);
    expect(isCut(0)).toBe(false);
    expect(isCut(null)).toBe(false);
  });
});

describe("clampTo", () => {
  it("prende o valor no intervalo", () => {
    expect(clampTo(ADJUSTMENT, -12.5)).toBe(-12);
    expect(clampTo(ADJUSTMENT, 6.5)).toBe(6);
    expect(clampTo(ADJUSTMENT, 1.5)).toBe(1.5);
  });
});

describe("sessionLevels", () => {
  it("usa o medidor ao vivo do próprio jogo", () => {
    const frame = { session: 2, inputLufs: -14, outputLufs: -18 };
    expect(sessionLevels(session, frame)).toEqual({ inputLufs: -14, outputLufs: -18 });
  });
  it("mostra o volume conhecido enquanto o medidor não chega ou é de outro jogo", () => {
    expect(sessionLevels(session, null)).toEqual({ inputLufs: -17, outputLufs: -21 });
    expect(sessionLevels(session, { session: 1, inputLufs: -9, outputLufs: -9 })).toEqual({ inputLufs: -17, outputLufs: -21 });
  });
});
