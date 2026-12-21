import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { toLufs } from "./levels";
import type { Library, Snapshot } from "./protocol";
import { SampleEngine, type Sample } from "./sample";

const art = { cover: null, banner: null, hero: null };
const LOUD = { game: "exe:alto.exe", title: "Alto", art, loudnessLufs: -12, lastSeen: 1000 };
const NEW = { game: "exe:novo.exe", title: "Novo", art };

/** Liga uma janela de mentira ao motor e guarda a última resposta dele. */
function connect(sample: Partial<Sample> = {}) {
  const engine = new SampleEngine({ games: [LOUD, NEW], referenceLufs: toLufs(47), ...sample });
  const last: { snapshot?: Snapshot; library?: Library } = {};
  const disconnect = engine.connect({
    snapshot: (snapshot) => (last.snapshot = snapshot),
    library: (library) => (last.library = library),
  });
  return { engine, last, disconnect };
}

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

describe("o motor de exemplo", () => {
  it("baixa o jogo aberto até o volume do jogador, e acompanha quando ele muda", () => {
    const { engine, last } = connect({ playing: LOUD.game });
    expect(last.snapshot?.sessions[0]?.gainDb).toBeCloseTo(toLufs(47) + 12);
    engine.send({ type: "setReference", lufs: -30 });
    expect(last.snapshot?.sessions[0]?.gainDb).toBeCloseTo(-18);
    expect(last.snapshot?.settings.referenceChosen).toBe(true);
  });

  it("abre um jogo novo na proteção escolhida e anda com a medição", () => {
    const { engine, last } = connect({ playing: NEW.game });
    engine.send({ type: "setBlindShield", db: -20 });
    const [opened] = last.snapshot?.sessions ?? [];
    expect(opened?.gainDb).toBe(-20);
    expect(opened?.state).toMatchObject({ kind: "measuring", heardSeconds: 14 });
    vi.advanceTimersByTime(1000);
    expect(last.snapshot?.sessions[0]?.state).toMatchObject({ kind: "measuring", heardSeconds: 15 });
  });

  it("termina a medição e leva o jogo até o volume do jogador", () => {
    const { last } = connect({ playing: NEW.game });
    vi.advanceTimersByTime(6000);
    const [measured] = last.snapshot?.sessions ?? [];
    expect(measured?.state).toEqual({ kind: "protecting" });
    expect((measured?.loudnessLufs ?? 0) + (measured?.gainDb ?? 0)).toBeCloseTo(toLufs(47));
    expect(last.library?.games.find(({ game }) => game === NEW.game)?.loudnessLufs).toBe(measured?.loudnessLufs);
  });

  it("sem proteção, o jogo toca no volume original", () => {
    const { engine, last } = connect({ playing: LOUD.game });
    engine.send({ type: "ignore", game: LOUD.game });
    expect(last.snapshot?.sessions[0]).toMatchObject({ gainDb: 0, state: { kind: "ignored" } });
  });

  it("o que não é um jogo sai do painel e continua na biblioteca", () => {
    const { engine, last } = connect({ playing: LOUD.game });
    engine.send({ type: "notAGame", game: LOUD.game });
    expect(last.snapshot?.sessions).toEqual([]);
    expect(last.library?.games.find(({ game }) => game === LOUD.game)?.isGame).toBe(false);
  });

  it("não mexe nos jogos de quem o criou", () => {
    const games = [{ ...LOUD }];
    const { engine } = connect({ games });
    engine.send({ type: "setAdjustment", game: LOUD.game, db: -3 });
    expect(games[0]).not.toHaveProperty("adjustmentDb");
  });

  it("para de falar com uma janela que fechou", () => {
    const { last, disconnect } = connect({ playing: NEW.game });
    disconnect();
    const before = last.snapshot;
    vi.advanceTimersByTime(5000);
    expect(last.snapshot).toBe(before);
  });
});
