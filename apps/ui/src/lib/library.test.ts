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
  art: { cover: null, banner: null, hero: null },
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
    expect(describeLibraryState(program, undefined, -20)).toMatchObject({ sign: "notAGame", text: "Não é um jogo" });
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
  it("diz o que o Stapes faz com um jogo medido e o que isso muda", () => {
    expect(describeLibraryState({ ...r6, gainDb: -10 }, undefined, -27.5)).toEqual({
      sign: "lowered",
      text: "Baixado até o seu volume",
      about: "Era umas duas vezes mais alto",
    });
    expect(describeLibraryState(forHonor, undefined, -21)).toEqual({
      sign: "fine",
      text: "Já é mais baixo",
      about: "Não precisa baixar",
    });
    expect(describeLibraryState({ ...forHonor, loudnessLufs: -21 }, undefined, -21).text).toBe("Já está no seu volume");
  });
  it("diz em que volume um jogo ajustado tocaria sozinho", () => {
    expect(describeLibraryState({ ...r6, adjustmentDb: -2 }, undefined, -20)).toEqual({
      sign: "adjusted",
      text: "Ajustado por você",
      about: "Sem o ajuste, tocaria em 50",
    });
  });
  it("um jogo sem proteção diz isso, parado ou tocando", () => {
    const kept = { ...r6, ignored: true };
    const written = { sign: "unprotected", text: "Sem proteção", about: "Toca no volume original" };
    expect(describeLibraryState(kept, undefined, -21)).toEqual(written);
    expect(describeLibraryState(kept, playing({ kind: "ignored" }), -21)).toEqual(written);
  });
  it("com o jogo aberto, diz o que acontece agora", () => {
    expect(describeLibraryState(r6, playing({ kind: "protecting" }), -21)).toEqual({
      sign: "lowered",
      text: "Protegendo agora",
      about: "Baixado até o seu volume",
    });
    const measuring: SessionState = { kind: "measuring", heardSeconds: 3, neededSeconds: 20 };
    expect(describeLibraryState(r6, playing(measuring), -21)).toEqual({
      sign: "unmeasured",
      text: "Medindo agora",
      about: "Começa baixo até ser medido",
    });
  });
  it("separa o nunca aberto do aberto sem medição", () => {
    expect(describeLibraryState(hades, undefined, -21)).toMatchObject({ sign: "unmeasured", text: "Nunca aberto" });
    expect(describeLibraryState(game({ lastSeenMs: 5 }), undefined, -21).text).toBe("Ainda sem medição");
  });
});
