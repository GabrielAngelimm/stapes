import { describe, expect, it } from "vitest";

import { blockedBy, consequences, type Action } from "./actions";
import type { Game } from "./game";

/** "Seu volume" em 47. */
const REFERENCE = -20.893;
const game: Game = {
  game: "steam:1",
  title: "Jogo",
  art: { cover: null, banner: null, hero: null },
  isGame: true,
  ignored: false,
  loudnessLufs: -12,
  gainDb: 0,
  adjustmentDb: 0,
  playing: false,
  measuring: null,
  remeasuresNextTime: false,
};
const changes = (action: Action, known: Partial<Game> = {}) => consequences(action, { ...game, ...known }, REFERENCE)[0];

describe("desligar a proteção", () => {
  it("diz até onde o jogo sobe, e quanto mais alto isso soa", () => {
    expect(changes("ignore")).toBe("Vai tocar em 87, umas duas vezes mais alto.");
    expect(changes("ignore", { playing: true })).toBe("Sobe para 87 agora, umas duas vezes mais alto.");
  });
  it("conta o ajuste do jogador, que também some", () => {
    expect(changes("ignore", { adjustmentDb: -12.33 })).toBe("Vai tocar em 87, mais de três vezes mais alto.");
    expect(changes("ignore", { loudnessLufs: -26, adjustmentDb: -4 })).toBe("Vai tocar em 33, um pouco mais alto.");
  });
  it("diz por que nada muda num jogo que já toca no original", () => {
    expect(changes("ignore", { loudnessLufs: -26 })).toBe("Hoje nada muda. Ele já é mais baixo.");
    expect(changes("ignore", { loudnessLufs: REFERENCE })).toBe("Hoje nada muda. Ele já está no seu volume.");
    expect(changes("ignore", { adjustmentDb: 8.893 })).toBe("Hoje nada muda. Você o deixou no original.");
  });
  it("avisa de um jogo que ninguém mediu", () => {
    const [change, risk] = consequences("ignore", { ...game, loudnessLufs: null, playing: true }, REFERENCE);
    expect(change).toBe("O jogo volta ao volume original agora.");
    expect(risk).toBe("Ainda não foi medido e pode ser alto demais.");
  });
});

describe("ligar a proteção de novo", () => {
  it("diz até onde o jogo baixa, e por quê", () => {
    expect(changes("protect")).toBe("Vai tocar em 47, no seu volume.");
    expect(changes("protect", { playing: true })).toBe("Baixa para 47 agora, no seu volume.");
    expect(changes("protect", { adjustmentDb: -4 })).toBe("Vai tocar em 36, com o seu ajuste.");
  });
  it("diz por que nada muda", () => {
    expect(changes("protect", { loudnessLufs: -26 })).toBe("Hoje nada muda. Ele já é mais baixo.");
    expect(changes("protect", { adjustmentDb: 8.893 })).toBe("Hoje nada muda. Você o deixou no original.");
  });
  it("um jogo que ninguém mediu volta a abrir mais baixo", () => {
    expect(changes("protect", { loudnessLufs: null })).toBe("Ele abre mais baixo até ser medido.");
    expect(changes("protect", { loudnessLufs: null, playing: true })).toBe("Ele baixa agora, até ser medido.");
  });
});

describe("medir de novo", () => {
  it("só mexe no que vem depois de fechar o jogo", () => {
    expect(changes("remeasure", { playing: true })).toBe("O volume de agora vale até o jogo fechar.");
    expect(changes("remeasure")).toBe("Use se você mudou o volume dentro do jogo.");
  });
  it("só dá para refazer uma medição que existe", () => {
    const blocked = (known: Partial<Game>) => blockedBy("remeasure", { ...game, ...known });
    expect(blocked({})).toBeNull();
    expect(blocked({ loudnessLufs: null })).toBe("Ainda não foi medido");
    expect(blocked({ remeasuresNextTime: true })).toBe("Fica para a próxima vez que abrir");
    expect(blocked({ loudnessLufs: null, ignored: true })).toBe("Só com a proteção ligada");
  });
  it("as outras ações valem sempre", () => {
    expect(blockedBy("ignore", { ...game, loudnessLufs: null })).toBeNull();
  });
});

describe("o que é ou não é um jogo", () => {
  it("tirar da biblioteca diz o que muda agora e onde achar de volta", () => {
    expect(changes("notAGame", { playing: true })).toBe("O som dele volta ao volume original agora.");
    expect(changes("notAGame")).toBe("O Stapes não mexe mais no som dele.");
    expect(consequences("notAGame", game, REFERENCE)[1]).toContain("Não são jogos");
  });
  it("trazer de volta não liga uma proteção que estava desligada", () => {
    expect(consequences("isAGame", { ...game, ignored: true }, REFERENCE)[1]).toBe("A proteção dele continua desligada.");
    expect(consequences("isAGame", game, REFERENCE)[1]).toBe("Se for alto demais, o Stapes baixa.");
  });
});
