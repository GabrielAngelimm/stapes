import { describe, expect, it } from "vitest";

import {
  describeChange,
  describeLevel,
  describeLouder,
  describeOpenGame,
  describeStatus,
  describeWhen,
  explainVolume,
  formatTechnical,
} from "./format";
import { openGame, type Game } from "./game";
import { toLufs } from "./levels";
import type { SessionView } from "./protocol";

const REFERENCE = toLufs(47);
const session: SessionView = {
  id: 1,
  game: "steam:1",
  title: "Jogo",
  state: { kind: "protecting" },
  gainDb: REFERENCE + 12,
  adjustmentDb: 0,
  loudnessLufs: -12,
  art: { cover: null, banner: null, hero: null },
};
const measuring = { kind: "measuring", heardSeconds: 3, neededSeconds: 20 } as const;
const loud = openGame(session);

describe("números", () => {
  it("escreve os valores técnicos com vírgula, menos tipográfico e unidade, sem quebrar a linha", () => {
    expect(formatTechnical(-8.6, "dB")).toBe("−8,6\u00a0dB");
    expect(formatTechnical(-17.5, "LUFS")).toBe("−17,5\u00a0LUFS");
    expect(formatTechnical(-0.04, "dB")).toBe("0,0\u00a0dB");
  });
  it("diz de onde o volume veio, ou que é o original", () => {
    expect(describeChange({ original: 87, playing: 47, lowered: true })).toBe("era 87");
    expect(describeChange({ original: 22, playing: 22, lowered: false })).toBe("original");
  });
});

describe("comparações em palavras", () => {
  it("diz em vezes quanto um som é mais alto que outro", () => {
    expect(describeLouder(3.4)).toBe("um pouco mais alto");
    expect(describeLouder(6)).toBe("uma vez e meia mais alto");
    expect(describeLouder(8.9)).toBe("umas duas vezes mais alto");
    expect(describeLouder(13)).toBe("duas vezes e meia mais alto");
    expect(describeLouder(16)).toBe("umas três vezes mais alto");
    expect(describeLouder(25)).toBe("mais de três vezes mais alto");
  });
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

describe("um jogo aberto, numa linha", () => {
  const described = (game: Game) => describeOpenGame(game, REFERENCE);

  it("diz por que ele toca no volume em que toca", () => {
    expect(described(loud)).toBe("Baixado até o seu volume");
    expect(described({ ...loud, loudnessLufs: -32 })).toBe("Já é mais baixo");
    expect(described({ ...loud, loudnessLufs: REFERENCE })).toBe("Já está no seu volume");
    expect(described({ ...loud, adjustmentDb: -2 })).toBe("Ajustado por você");
  });
  it("sem proteção ou sem medição, diz isso", () => {
    expect(described({ ...loud, ignored: true })).toBe("Sem proteção");
    expect(described(openGame({ ...session, loudnessLufs: null, state: measuring }))).toBe("Começa baixo até ser medido");
  });
});

describe("o volume de um jogo, explicado", () => {
  const explained = (game: Partial<Game>) => explainVolume({ ...loud, ...game }, REFERENCE);

  it("diz quanto mais alto ele seria sem o Stapes", () => {
    expect(explained({})).toEqual(["Baixado até o seu volume.", "Sem isso, seria umas duas vezes mais alto."]);
  });
  it("não muda enquanto o volume ainda desliza até o lugar", () => {
    expect(explained({ gainDb: -2 })).toEqual(explained({}));
  });
  it("deixa a segunda linha para o caminho de volta de um jogo ajustado", () => {
    expect(explained({ adjustmentDb: -2 })).toEqual(["Você ajustou o volume deste jogo.", null]);
  });
  it("separa o que já está no volume do jogador do que é mais baixo", () => {
    expect(explained({ loudnessLufs: REFERENCE })[0]).toBe("Já está no seu volume.");
    expect(explained({ loudnessLufs: -32 })[0]).toBe("Já é mais baixo que o seu volume.");
  });
  it("a proteção desligada vem antes de tudo, e depois o que ainda vai ser medido", () => {
    const again = { adjustmentDb: -2, remeasuresNextTime: true };
    expect(explained({ ...again, ignored: true })[0]).toBe("A proteção está desligada.");
    expect(explained(again)[0]).toBe("Este volume vale até o jogo fechar.");
    expect(explained({ measuring })[0]).toBe("O jogo fica mais baixo até ser medido.");
    expect(explained({ loudnessLufs: null })[0]).toBe("O jogo abre mais baixo até ser medido.");
  });
});

describe("o estado do Stapes", () => {
  it("é o que ele faz com o jogo aberto", () => {
    expect(describeStatus(session)).toEqual({ text: "Protegendo", tone: "on" });
    expect(describeStatus({ ...session, state: measuring })).toEqual({ text: "Medindo", tone: "wait" });
  });
  it("sem jogo, ou com a proteção dele desligada, é esperar", () => {
    expect(describeStatus(undefined)).toEqual({ text: "Em espera", tone: "idle" });
    expect(describeStatus({ ...session, state: { kind: "ignored" } })).toEqual({ text: "Em espera", tone: "idle" });
  });
});

describe("quando um jogo foi visto", () => {
  it("fala como quem lembra", () => {
    const now = new Date(2026, 10, 29, 22, 0).getTime();
    expect(describeWhen(new Date(2026, 10, 29, 21, 12).getTime(), now)).toBe("hoje às 21:12");
    expect(describeWhen(new Date(2026, 10, 28, 20, 0).getTime(), now)).toBe("ontem");
    expect(describeWhen(new Date(2026, 10, 25, 20, 0).getTime(), now)).toBe("há 4 dias");
  });
  it("depois de uma semana, arredonda como quem lembra", () => {
    const now = new Date(2026, 10, 29, 22, 0).getTime();
    const described = (days: number) => describeWhen(new Date(2026, 10, 29 - days, 20, 0).getTime(), now);
    expect([7, 20, 30, 200, 364, 400, 800].map(described)).toEqual([
      "há 1 semana",
      "há 2 semanas",
      "há 1 mês",
      "há 6 meses",
      "há 12 meses",
      "há 1 ano",
      "há 2 anos",
    ]);
  });
});
