import { describe, expect, it } from "vitest";

import { closedGame, openGame, withAdjustment, withSessions } from "./game";
import type { LibraryGame, SessionView } from "./protocol";

const art = { cover: null, banner: null, hero: null };
const row: LibraryGame = {
  game: "steam:1",
  title: "Jogo",
  isGame: true,
  ignored: false,
  loudnessLufs: -12,
  gainDb: -8,
  adjustmentDb: 0,
  lastSeenMs: 5,
  art,
};
const session: SessionView = {
  id: 1,
  game: "steam:1",
  title: "Jogo",
  state: { kind: "protecting" },
  gainDb: -6,
  adjustmentDb: 2,
  loudnessLufs: -14,
  art,
};

describe("um jogo aberto", () => {
  it("diz quanto já foi ouvido enquanto é medido", () => {
    const measuring = { kind: "measuring", heardSeconds: 3, neededSeconds: 20 } as const;
    expect(openGame({ ...session, state: measuring })).toMatchObject({ playing: true, measuring, ignored: false });
    expect(openGame({ ...session, state: { kind: "ignored" } })).toMatchObject({ measuring: null, ignored: true });
  });
});

describe("a biblioteca com o que acontece agora", () => {
  const closed = closedGame(row);
  const unmeasured = closedGame({ ...row, loudnessLufs: null, gainDb: null });

  it("de um jogo fechado, vale o que foi guardado", () => {
    expect(closed).toEqual({ ...row, playing: false, measuring: null, remeasuresNextTime: false });
    expect(unmeasured.gainDb).toBe(0);
  });
  it("de um jogo aberto, vale o que a sessão dele diz, e os outros continuam os mesmos", () => {
    const other = closedGame({ ...row, game: "steam:2" });
    const [open, still] = withSessions([closed, other], [session]);
    expect(open).toMatchObject({ playing: true, loudnessLufs: -14, gainDb: -6, adjustmentDb: 2, lastSeenMs: 5 });
    expect(open?.remeasuresNextTime).toBe(false);
    expect(still).toBe(other);
  });
  it("um volume que o motor não guardou vale só até o jogo fechar", () => {
    const [open] = withSessions([unmeasured], [session]);
    expect(open).toMatchObject({ loudnessLufs: -14, remeasuresNextTime: true });
  });
});

describe("o mesmo jogo com outro ajuste", () => {
  it("toca onde o motor o deixaria", () => {
    expect(withAdjustment(openGame(session), -3, -20)).toMatchObject({ adjustmentDb: -3, gainDb: -9 });
  });
  it("sem proteção ou sem medição, nada muda", () => {
    const ignored = openGame({ ...session, state: { kind: "ignored" }, gainDb: 0 });
    expect(withAdjustment(ignored, -3, -20)).toBe(ignored);
    const unmeasured = openGame({ ...session, loudnessLufs: null });
    expect(withAdjustment(unmeasured, -3, -20)).toBe(unmeasured);
  });
});
