import { describe, expect, it } from "vitest";

import { countByFilter, describeLibraryState, matchesFilter, matchesSearch, sortLibrary } from "./library";
import type { LibraryGame, SessionState, SessionView } from "./protocol";

const game = (overrides: Partial<LibraryGame>): LibraryGame => ({
  game: "steam:1",
  title: "Jogo",
  isGame: true,
  ignored: false,
  loudnessLufs: null,
  gainDb: null,
  adjustmentDb: 0,
  source: { kind: "unknown" },
  lastSeenMs: null,
  art: { cover: null, banner: null },
  ...overrides,
});

const r6 = game({ game: "steam:359550", title: "Rainbow Six Siege", loudnessLufs: -17.5, gainDb: -3.5, source: { kind: "measured" }, lastSeenMs: 300 });
const forHonor = game({ game: "steam:304390", title: "FOR HONOR", loudnessLufs: -27, gainDb: 0, source: { kind: "measured" }, lastSeenMs: 200 });
const hades = game({ game: "steam:1145350", title: "Hades II" });
const elden = game({ game: "steam:1245620", title: "Elden Ring" });
const dsx = game({ game: "steam:1812620", title: "DSX", ignored: true, lastSeenMs: 100 });

const playing = (state: SessionState): SessionView => ({
  id: 1,
  game: r6.game,
  title: r6.title,
  state,
  gainDb: -3.5,
  adjustmentDb: 0,
  loudnessLufs: -17.5,
  source: { kind: "measured" },
  art: r6.art,
});

describe("sortLibrary", () => {
  it("põe o jogo tocando primeiro, os abertos por data e os nunca abertos por nome", () => {
    const sorted = sortLibrary([dsx, hades, forHonor, elden, r6], new Set(["steam:304390"]));
    expect(sorted.map((g) => g.title)).toEqual(["FOR HONOR", "Rainbow Six Siege", "DSX", "Elden Ring", "Hades II"]);
  });
});

describe("filtros", () => {
  it("conta cada filtro", () => {
    expect(countByFilter([r6, forHonor, hades, elden, dsx])).toEqual({ all: 5, measured: 2, never: 2, ignored: 1, notGames: 0 });
  });
  it("um programa que não é jogo só aparece no filtro dele", () => {
    const program = game({ isGame: false, ignored: true, loudnessLufs: -12 });
    expect(countByFilter([program])).toEqual({ all: 0, measured: 0, never: 0, ignored: 0, notGames: 1 });
    expect(describeLibraryState(program, undefined, -20).text).toBe("Não é um jogo");
  });
  it("um jogo que nunca é baixado não aparece entre os nunca abertos", () => {
    expect(matchesFilter(game({ ignored: true }), "never")).toBe(false);
  });
});

describe("matchesSearch", () => {
  it("ignora acentos e caixa", () => {
    expect(matchesSearch(game({ title: "Pokémon Legends" }), "pokemon")).toBe(true);
    expect(matchesSearch(forHonor, "honor")).toBe(true);
    expect(matchesSearch(forHonor, "siege")).toBe(false);
  });
  it("uma busca vazia mostra tudo", () => {
    expect(matchesSearch(hades, "  ")).toBe(true);
  });
});

describe("describeLibraryState", () => {
  it("diz por que um jogo medido toca no volume em que toca", () => {
    expect(describeLibraryState(r6, undefined, -21).text).toBe("No seu volume");
    expect(describeLibraryState(forHonor, undefined, -21).text).toBe("Já é mais baixo");
    expect(describeLibraryState({ ...r6, adjustmentDb: -2 }, undefined, -21).text).toBe("Com o seu ajuste");
  });
  it("um jogo que nunca é baixado diz isso, parado ou tocando", () => {
    const kept = { ...r6, ignored: true };
    const written = { text: "Sem proteção", tone: "idle", bars: false };
    expect(describeLibraryState(kept, undefined, -21)).toEqual(written);
    expect(describeLibraryState(kept, playing({ kind: "ignored" }), -21)).toEqual(written);
  });
  it("usa o estado da sessão quando o jogo está tocando", () => {
    expect(describeLibraryState(r6, playing({ kind: "protecting" }), -21)).toEqual({ text: "Protegendo", tone: "on", bars: true });
  });
  it("separa o nunca aberto do aberto sem medição", () => {
    expect(describeLibraryState(hades, undefined, -21).text).toBe("Nunca aberto");
    expect(describeLibraryState(game({ lastSeenMs: 5 }), undefined, -21).text).toBe("Ainda sem medição");
  });
});
