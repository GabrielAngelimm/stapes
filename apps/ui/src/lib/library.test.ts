import { describe, expect, it } from "vitest";

import type { LibraryEntry } from "./game";
import { countByFilter, describeState, matchesFilter, matchesSearch, sortLibrary } from "./library";

const game = (known: Partial<LibraryEntry>): LibraryEntry => ({
  game: "steam:1",
  title: "Jogo",
  art: { cover: null, banner: null, hero: null },
  isGame: true,
  ignored: false,
  loudnessLufs: null,
  gainDb: 0,
  adjustmentDb: 0,
  playing: false,
  measuring: null,
  remeasuresNextTime: false,
  lastSeenMs: null,
  ...known,
});

const r6 = game({ title: "Rainbow Six Siege", loudnessLufs: -17.5, gainDb: -3.5, lastSeenMs: 300 });
const forHonor = game({ title: "FOR HONOR", loudnessLufs: -27, lastSeenMs: 200 });
const hades = game({ title: "Hades II" });
const elden = game({ title: "Elden Ring" });
const dsx = game({ title: "DSX", ignored: true, lastSeenMs: 100 });

describe("a ordem da biblioteca", () => {
  it("põe o jogo tocando primeiro, os abertos por data e os nunca abertos por nome", () => {
    const sorted = sortLibrary([dsx, hades, { ...forHonor, playing: true }, elden, r6]);
    expect(sorted.map(({ title }) => title)).toEqual(["FOR HONOR", "Rainbow Six Siege", "DSX", "Elden Ring", "Hades II"]);
  });
});

describe("os filtros", () => {
  it("contam os jogos de cada um", () => {
    expect(countByFilter([r6, forHonor, hades, elden, dsx])).toEqual({ all: 5, measured: 2, never: 2, ignored: 1, notGames: 0 });
  });
  it("um programa que não é jogo só aparece no dele", () => {
    const program = game({ isGame: false, ignored: true, loudnessLufs: -12 });
    expect(countByFilter([program])).toEqual({ all: 0, measured: 0, never: 0, ignored: 0, notGames: 1 });
  });
  it("entre os nunca abertos, só os que o Stapes nunca viu tocar", () => {
    expect([r6, forHonor, hades, elden, dsx].filter((game) => matchesFilter(game, "never"))).toEqual([hades, elden]);
  });
  it("um jogo sem proteção não aparece entre os nunca abertos", () => {
    expect(matchesFilter(game({ ignored: true }), "never")).toBe(false);
  });
});

describe("a busca", () => {
  it("ignora acentos e caixa", () => {
    expect(matchesSearch({ title: "Pokémon Legends" }, "pokemon")).toBe(true);
    expect(matchesSearch(forHonor, "honor")).toBe(true);
    expect(matchesSearch(forHonor, "siege")).toBe(false);
  });
  it("ignora marcas, apóstrofos e pontuação, dos dois lados", () => {
    expect(matchesSearch({ title: "Tom Clancy's Rainbow Six® Siege" }, "rainbow six siege")).toBe(true);
    expect(matchesSearch({ title: "Baldur’s Gate 3" }, "baldur's")).toBe(true);
    expect(matchesSearch({ title: "Divinity: Original Sin 2™" }, "divinity original sin 2")).toBe(true);
    expect(matchesSearch({ title: "NieR:Automata™" }, "nier automata")).toBe(true);
  });
  it("acha nomes em outros alfabetos", () => {
    expect(matchesSearch({ title: "龍が如く" }, "龍")).toBe(true);
  });
  it("vazia, mostra tudo", () => {
    expect(matchesSearch(hades, "  ")).toBe(true);
  });
});

describe("o estado de um jogo na lista", () => {
  it("diz o que o Stapes faz com um jogo medido e o que isso muda", () => {
    expect(describeState(r6, -27.5)).toEqual({
      sign: "lowered",
      text: "Baixado até o seu volume",
      about: "Era umas duas vezes mais alto",
    });
    expect(describeState(forHonor, -21)).toEqual({ sign: "fine", text: "Já é mais baixo", about: "Não precisa baixar" });
    expect(describeState({ ...forHonor, loudnessLufs: -21 }, -21).text).toBe("Já está no seu volume");
  });
  it("diz em que volume um jogo ajustado tocaria sozinho", () => {
    expect(describeState({ ...r6, adjustmentDb: -2 }, -20)).toEqual({
      sign: "adjusted",
      text: "Ajustado por você",
      about: "Sem o ajuste, tocaria em 50",
    });
  });
  it("um jogo sem proteção diz isso, parado ou tocando", () => {
    const written = { sign: "unprotected", text: "Sem proteção", about: "Toca no volume original" };
    expect(describeState({ ...r6, ignored: true }, -21)).toEqual(written);
    expect(describeState({ ...r6, ignored: true, playing: true }, -21)).toEqual(written);
  });
  it("com o jogo aberto, diz o que acontece agora", () => {
    expect(describeState({ ...r6, playing: true }, -21)).toEqual({
      sign: "lowered",
      text: "Protegendo agora",
      about: "Baixado até o seu volume",
    });
    const measuring = { kind: "measuring", heardSeconds: 3, neededSeconds: 20 } as const;
    expect(describeState({ ...hades, playing: true, measuring }, -21)).toEqual({
      sign: "unmeasured",
      text: "Medindo agora",
      about: "Começa baixo até ser medido",
    });
  });
  it("separa o nunca aberto do aberto sem medição", () => {
    expect(describeState(hades, -21)).toMatchObject({ sign: "unmeasured", text: "Nunca aberto" });
    expect(describeState(game({ lastSeenMs: 5 }), -21).text).toBe("Ainda sem medição");
  });
  it("de um programa, diz que o Stapes não mexe nele", () => {
    expect(describeState(game({ isGame: false, loudnessLufs: -12 }), -21)).toMatchObject({ sign: "notAGame", text: "Não é um jogo" });
  });
});
