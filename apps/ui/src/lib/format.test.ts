import { describe, expect, it } from "vitest";

import {
  describeLevel,
  describeLouder,
  describeBringingBack,
  describeRemeasuring,
  describeRemoving,
  describeChange,
  describeSession,
  describeSource,
  describeState,
  describeTurningOff,
  describeTurningOn,
  describeVolume,
  describeWhen,
  formatAutomatic,
  formatLevel,
  formatTechnical,
} from "./format";
import type { SessionView } from "./protocol";

const NBSP = " ";

describe("números", () => {
  it("mostra o volume como um número inteiro, sem unidade", () => {
    expect(formatLevel(-20.893)).toBe("47");
  });
  it("escreve os valores técnicos com vírgula, menos tipográfico e unidade", () => {
    expect(formatTechnical(-8.6, "dB")).toBe(`−8,6${NBSP}dB`);
    expect(formatTechnical(-17.5, "LUFS")).toBe(`−17,5${NBSP}LUFS`);
    expect(formatTechnical(-0.04, "dB")).toBe(`0,0${NBSP}dB`);
  });
});

describe("describeChange", () => {
  it("diz de onde o volume veio, ou que é o original", () => {
    expect(describeChange({ original: 87, playing: 47, lowered: true })).toBe("era 87");
    expect(describeChange({ original: 22, playing: 22, lowered: false })).toBe("original");
  });
});

describe("describeVolume", () => {
  const game = (loudnessLufs: number, gainDb: number, adjustmentDb = 0) => ({ loudnessLufs, gainDb, adjustmentDb });

  it("separa o baixado do que já é mais baixo", () => {
    expect(describeVolume(game(-12, -8), -20)).toBe("Baixado até o seu volume");
    expect(describeVolume(game(-32, 0), -20)).toBe("Já é mais baixo");
  });
  it("um jogo igual ao volume do jogador está no volume dele", () => {
    expect(describeVolume(game(-17.5, 0), -17.5)).toBe("Já está no seu volume");
  });
  it("diz quando o jogador mudou o volume só daquele jogo", () => {
    expect(describeVolume(game(-12, -10, -2), -20)).toBe("Ajustado por você");
  });
});

describe("describeLouder", () => {
  it("diz em vezes quanto um som é mais alto que outro", () => {
    expect(describeLouder(3.4)).toBe("um pouco mais alto");
    expect(describeLouder(6)).toBe("uma vez e meia mais alto");
    expect(describeLouder(8.9)).toBe("umas duas vezes mais alto");
    expect(describeLouder(13)).toBe("duas vezes e meia mais alto");
    expect(describeLouder(16)).toBe("umas três vezes mais alto");
    expect(describeLouder(25)).toBe("mais de três vezes mais alto");
  });
});

describe("describeLevel", () => {
  it("compara um número da escala com os jogos mais altos", () => {
    expect(describeLevel(22)).toBe("Um quinto do volume dos mais altos");
    expect(describeLevel(33)).toBe("Um terço do volume dos mais altos");
    expect(describeLevel(50)).toBe("Metade do volume dos mais altos");
    expect(describeLevel(67)).toBe("Dois terços do volume dos mais altos");
    expect(describeLevel(85)).toBe("Quase tão alto quanto os mais altos");
  });

  it("diz quando o controle não vai além", () => {
    expect(describeLevel(20)).toBe("O mínimo, um quinto dos mais altos");
    expect(describeLevel(90)).toBe("O máximo, quase como os mais altos");
  });
});

describe("textos de estado", () => {
  const session: SessionView = {
    id: 1,
    game: "steam:1",
    title: "Jogo",
    state: { kind: "protecting" },
    gainDb: -8,
    adjustmentDb: 0,
    loudnessLufs: -12,
    source: { kind: "measured" },
    art: { cover: null, banner: null, hero: null },
  };

  it("diz o que o Stapes fez com o jogo aberto", () => {
    expect(describeSession(session, -20)).toBe("Baixado até o seu volume");
    expect(describeSession({ ...session, state: { kind: "adjusting" } }, -20)).toBe("Acabou de ser medido");
    expect(describeSession({ ...session, gainDb: 0, state: { kind: "ignored" } }, -20)).toBe("Sem proteção");
    const measuring = { kind: "measuring", heardSeconds: 3, neededSeconds: 20 } as const;
    expect(describeSession({ ...session, loudnessLufs: null, state: measuring }, -20)).toBe("Começa baixo até ser medido");
  });
  it("descreve a origem do volume", () => {
    expect(describeSource({ kind: "community", measurements: 2418 })).toBe("Comunidade, 2.418 medições");
    expect(describeSource({ kind: "measured" })).toBe("Medido neste PC");
  });
  it("descreve o estado sem caixa alta", () => {
    expect(describeState({ kind: "measuring", heardSeconds: 14, neededSeconds: 20 })).toEqual({ text: "Medindo", tone: "wait" });
    expect(describeState({ kind: "protecting" })).toEqual({ text: "Protegendo", tone: "on" });
  });
  it("descreve quando o jogo foi visto", () => {
    const now = new Date(2026, 10, 29, 22, 0).getTime();
    expect(describeWhen(new Date(2026, 10, 29, 21, 12).getTime(), now)).toBe("hoje às 21:12");
    expect(describeWhen(new Date(2026, 10, 28, 20, 0).getTime(), now)).toBe("ontem");
    expect(describeWhen(new Date(2026, 10, 25, 20, 0).getTime(), now)).toBe("há 4 dias");
  });
});

describe("as perguntas antes de uma ação", () => {
  const reference = -20.893;
  const off = (loudnessLufs: number | null, adjustmentDb = 0, playing = false) =>
    describeTurningOff({ loudnessLufs, adjustmentDb }, reference, playing)[0];
  const on = (loudnessLufs: number | null, adjustmentDb = 0, playing = false) =>
    describeTurningOn({ loudnessLufs, adjustmentDb }, reference, playing)[0];

  it("diz a que volume o jogo volta sem o ajuste", () => {
    expect(formatAutomatic(-12, reference)).toBe("47");
    expect(formatAutomatic(-26, reference)).toBe(formatLevel(-26));
  });
  it("diz o que muda ao desligar a proteção", () => {
    expect(off(-12)).toBe(`Vai tocar em ${formatLevel(-12)}, ${describeLouder(-12 - reference)}.`);
    expect(off(-12, 0, true)).toMatch(/^Sobe para \d+ agora, /);
    expect(off(-26)).toBe("Hoje nada muda, porque ele já é mais baixo.");
    expect(off(-26, -4)).toBe(`Ele volta a tocar em ${formatLevel(-26)}, sem o seu ajuste.`);
    expect(off(null)).toBe("Ele vai tocar no volume original.");
    expect(off(null, 0, true)).toBe("O jogo volta ao volume original agora.");
  });
  it("diz o que muda ao ligar a proteção de novo", () => {
    expect(on(-12)).toBe("Vai tocar em 47, no seu volume.");
    expect(on(-12, 0, true)).toBe("Baixa para 47 agora, no seu volume.");
    expect(on(-12, -4)).toBe(`Vai tocar em ${formatLevel(reference - 4)}, com o seu ajuste.`);
    expect(on(-26)).toBe("Hoje nada muda, porque ele já é mais baixo.");
    expect(on(null)).toBe("Ele abre mais baixo até ser medido.");
    expect(on(null, 0, true)).toBe("Ele baixa agora, até ser medido.");
  });
  it("tirar da biblioteca diz o que muda agora e onde achar de volta", () => {
    expect(describeRemoving(true)[0]).toBe("O som dele volta ao volume original agora.");
    expect(describeRemoving(false)[0]).toBe("O Stapes não mexe mais no som dele.");
    expect(describeRemoving(false)[1]).toContain("Não são jogos");
  });
  it("trazer de volta não liga uma proteção que estava desligada", () => {
    expect(describeBringingBack(true)[1]).toBe("A proteção dele continua desligada.");
    expect(describeBringingBack(false)[1]).toBe("Se for alto demais, o Stapes baixa.");
  });
  it("medir de novo só mexe no que vem depois de fechar o jogo", () => {
    expect(describeRemeasuring(true)[0]).toBe("O volume de agora vale até o jogo fechar.");
    expect(describeRemeasuring(false)[0]).toBe("Use se você mudou o volume dentro do jogo.");
  });
});
