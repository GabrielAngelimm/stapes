import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { openGame } from "./game";
import { levelOf, toLufs } from "./levels";
import type { SessionView, ToEngine } from "./protocol";
import { GameTuning, YourVolume } from "./tuning.svelte";

const session: SessionView = {
  id: 1,
  game: "steam:1",
  title: "Jogo",
  state: { kind: "protecting" },
  gainDb: -8,
  adjustmentDb: 0,
  loudnessLufs: -12,
  art: { cover: null, banner: null, hero: null },
};

let sent: ToEngine[];
const send = (message: ToEngine) => void sent.push(message);

beforeEach(() => {
  sent = [];
  vi.useFakeTimers();
});
afterEach(() => void vi.useRealTimers());

describe("seu volume", () => {
  it("acompanha a mão do jogador, e o motor só ouve quando ele solta", () => {
    const volume = new YourVolume(() => -20, send);
    expect(volume.level).toBe(50);
    volume.hold(63);
    expect(volume).toMatchObject({ level: 63, held: true });
    expect(sent).toEqual([]);
    volume.choose(64);
    expect(volume).toMatchObject({ level: 64, held: false });
    expect(sent).toEqual([{ type: "setReference", lufs: toLufs(64) }]);
  });

  it("fica na escala do controle, mesmo com outro valor guardado", () => {
    expect(new YourVolume(() => -60, send).level).toBe(20);
    expect(new YourVolume(() => -5, send).level).toBe(90);
  });
});

describe("o volume de um jogo", () => {
  const tune = (known: SessionView = session) => new GameTuning(() => openGame(known), () => -20, send);

  it("mostra onde o jogo vai tocar enquanto o jogador arrasta", () => {
    const tuning = tune();
    tuning.hold(-3);
    expect(tuning.game).toMatchObject({ adjustmentDb: -3, gainDb: -11 });
    expect(sent).toEqual([]);
    tuning.release();
    expect(tuning.game).toMatchObject({ adjustmentDb: 0, gainDb: -8 });
  });

  it("diz para onde o volume volta, enquanto o ajuste muda alguma coisa", () => {
    const tuning = tune({ ...session, adjustmentDb: -3, gainDb: -11 });
    expect(tuning.wayBack).toBe(50);
    tuning.choose(0);
    expect(tuning.wayBack).toBeNull();
    expect(tune({ ...session, adjustmentDb: -3, state: { kind: "ignored" } }).wayBack).toBeNull();
  });

  it("sem escolha nenhuma, mostra o ganho que o motor aplica agora, mesmo no meio do caminho", () => {
    expect(tune({ ...session, gainDb: -10.5 }).game.gainDb).toBe(-10.5);
  });

  it("pede ao motor o ajuste escolhido, sempre o último", () => {
    const tuning = tune();
    tuning.choose(-3);
    tuning.choose(0);
    expect(tuning.game.adjustmentDb).toBe(0);
    expect(sent).toEqual([
      { type: "setAdjustment", game: "steam:1", db: -3 },
      { type: "setAdjustment", game: "steam:1", db: 0 },
    ]);
    expect(levelOf(-12 + tuning.game.gainDb)).toBe(50);
  });
});
