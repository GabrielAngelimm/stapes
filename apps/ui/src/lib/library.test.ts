import { describe, expect, it } from "vitest";

import {
  countByFilter,
  describeLibraryState,
  isBelowReference,
  matchesFilter,
  matchesSearch,
  sortLibrary,
} from "./library";
import type { LibraryGame, SessionView } from "./protocol";

const game = (overrides: Partial<LibraryGame>): LibraryGame => ({
  game: "steam:1",
  title: "Jogo",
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

describe("sortLibrary", () => {
  it("põe o jogo tocando primeiro, os abertos por data, os nunca abertos por nome e os ignorados no fim", () => {
    const sorted = sortLibrary([dsx, hades, forHonor, elden, r6], new Set(["steam:304390"]));
    expect(sorted.map((g) => g.title)).toEqual(["FOR HONOR", "Rainbow Six Siege", "Elden Ring", "Hades II", "DSX"]);
  });
});

describe("filtros", () => {
  it("conta cada filtro", () => {
    expect(countByFilter([r6, forHonor, hades, elden, dsx])).toEqual({ all: 5, measured: 2, never: 2, ignored: 1 });
  });
  it("um ignorado não aparece entre os nunca abertos", () => {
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
  it("diz quando o jogo já toca abaixo da referência", () => {
    expect(isBelowReference(forHonor, -21)).toBe(true);
    expect(describeLibraryState(forHonor, undefined, -21).text).toBe("Abaixo da referência");
  });
  it("mostra de onde veio o volume de um jogo cortado", () => {
    expect(describeLibraryState(r6, undefined, -21).text).toBe("Medido");
    expect(describeLibraryState({ ...r6, source: { kind: "adjusted" } }, undefined, -21).text).toBe("Com seu ajuste");
  });
  it("diz quando o contra susto deixa um jogo um pouco acima da referência como está", () => {
    expect(describeLibraryState({ ...r6, gainDb: 0 }, undefined, -21).text).toBe("Perto da referência");
  });
  it("usa o estado da sessão quando o jogo está tocando", () => {
    const session: SessionView = {
      id: 1,
      game: r6.game,
      title: r6.title,
      state: { kind: "protecting" },
      gainDb: -3.5,
      adjustmentDb: 0,
      loudnessLufs: -17.5,
      source: { kind: "measured" },
      art: r6.art,
    };
    expect(describeLibraryState(r6, session, -21)).toEqual({ text: "Protegendo", tone: "on", bars: true });
  });
  it("separa o nunca aberto do aberto sem medição", () => {
    expect(describeLibraryState(hades, undefined, -21).text).toBe("Nunca aberto");
    expect(describeLibraryState(game({ lastSeenMs: 5 }), undefined, -21).text).toBe("Ainda sem medição");
    expect(describeLibraryState(dsx, undefined, -21).text).toBe("Ignorado");
  });
});
