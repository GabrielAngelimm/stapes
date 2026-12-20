import { describe, expect, it } from "vitest";

import {
  METER_SEGMENTS,
  YOUR_VOLUME,
  clampTo,
  firstOpening,
  firstOpeningExample,
  gainFor,
  GAME_STEP,
  gameStops,
  limitOf,
  gameVolume,
  isAdjusted,
  isLouder,
  isSameAdjustment,
  measuredGames,
  meterSegments,
  nearestStop,
  neighborStop,
  sessionLevels,
  toLevel,
  toLufs,
} from "./levels";
import type { LibraryGame, SessionView } from "./protocol";

const session: SessionView = {
  id: 2,
  game: "steam:1",
  title: "Jogo",
  state: { kind: "protecting" },
  gainDb: -4,
  adjustmentDb: 0,
  loudnessLufs: -17,
  source: { kind: "measured" },
  art: { cover: null, banner: null, hero: null },
};

describe("a escala do jogador", () => {
  it("dá aos jogos de verdade os números do ADR 0012", () => {
    const games = { unravel: -32, forHonor: -27, residentEvil: -20.1, rainbowSix: -17.5, veryLoud: -12 };
    const levels = Object.values(games).map((lufs) => Math.round(toLevel(lufs)));
    expect(levels).toEqual([22, 31, 50, 59, 87]);
  });
  it("dobra o número quando o som soa duas vezes mais alto", () => {
    expect(toLevel(-20)).toBeCloseTo(2 * toLevel(-30));
  });
  it("vai e volta sem mudar o número", () => {
    for (let level = YOUR_VOLUME.min; level <= YOUR_VOLUME.max; level += 1) {
      expect(toLevel(Math.fround(toLufs(level)))).toBeCloseTo(level, 3);
    }
  });
  it("não passa de 100, nem com um jogo ainda mais alto", () => {
    expect(toLevel(-6)).toBe(100);
    expect(toLevel(-Infinity)).toBe(0);
  });
  it("compara um jogo com o volume do jogador pelos números que ele vê", () => {
    expect(isLouder(-17.5, -20)).toBe(true);
    expect(isLouder(-19.95, -20)).toBe(false);
    expect(isLouder(-32, -20)).toBe(false);
  });
});

describe("gameVolume", () => {
  it("diz de quanto para quanto um jogo foi baixado", () => {
    expect(gameVolume({ loudnessLufs: -12, gainDb: -8.89 })).toEqual({ original: 87, playing: 47, lowered: true });
  });
  it("não chama de baixado um corte que some no arredondamento", () => {
    expect(gameVolume({ loudnessLufs: -19.95, gainDb: -0.05 })).toEqual({ original: 50, playing: 50, lowered: false });
  });
  it("não tem número para um jogo que ninguém mediu", () => {
    expect(gameVolume({ loudnessLufs: null, gainDb: -12 })).toBeNull();
  });
});

describe("gainFor", () => {
  it("baixa o jogo mais alto e deixa o mais baixo como está", () => {
    expect(gainFor(-12, 0, -20)).toBe(-8);
    expect(gainFor(-32, 0, -20)).toBe(0);
  });
  it("nunca passa do volume original, nem com ajuste", () => {
    expect(gainFor(-12, 20, -20)).toBe(0);
    expect(gainFor(-32, 3, -20)).toBe(0);
  });
});

describe("gameStops", () => {
  const { wide, fine } = GAME_STEP;
  const levels = (loudness: number, reference: number, step: number = wide) =>
    gameStops(loudness, reference, step).map((stop) => stop.level);

  it("anda de 5 em 5 até o original, e para no volume automático", () => {
    expect(levels(-12, toLufs(47))).toEqual([10, 15, 20, 25, 30, 35, 40, 45, 47, 50, 55, 60, 65, 70, 75, 80, 85, 87]);
  });
  it("leva de volta ao automático com ajuste zero", () => {
    for (const step of [wide, fine]) {
      const automatic = gameStops(-12, toLufs(47), step).find((stop) => stop.level === 47);
      expect(automatic?.adjustmentDb).toBe(0);
    }
  });
  it("passa por todos os números ao arrastar, e nunca do original", () => {
    expect(levels(-32, -20, fine)).toEqual(Array.from({ length: 18 }, (_, index) => index + 5));
  });
  it("não sobe um jogo que já é mais baixo que o volume do jogador", () => {
    expect(levels(-32, -20)).toEqual([5, 10, 15, 20, 22]);
  });
  it("põe o jogo no número escolhido", () => {
    for (const { level, adjustmentDb } of gameStops(-12, toLufs(47), fine)) {
      const gainDb = gainFor(-12, adjustmentDb, toLufs(47));
      expect(gameVolume({ loudnessLufs: -12, gainDb })?.playing).toBe(level);
    }
  });
});

describe("measuredGames", () => {
  it("lista só os medidos, do mais alto ao mais baixo", () => {
    const game = (title: string, loudnessLufs: number | null) => ({ title, loudnessLufs, isGame: true }) as LibraryGame;
    const listed = measuredGames([game("baixo", -32), game("novo", null), game("alto", -12)]);
    expect(listed.map((g) => g.title)).toEqual(["alto", "baixo"]);
  });
});

describe("firstOpening", () => {
  it("escolhe a opção mais próxima do que está guardado", () => {
    expect(firstOpening(-12).label).toBe("Médio");
    expect(firstOpening(-18).label).toBe("Forte");
    expect(firstOpening(-7).label).toBe("Leve");
  });
});

describe("clampTo", () => {
  it("prende o valor no intervalo", () => {
    expect(clampTo(YOUR_VOLUME, 12)).toBe(20);
    expect(clampTo(YOUR_VOLUME, 99)).toBe(90);
    expect(clampTo(YOUR_VOLUME, 47)).toBe(47);
  });
});

describe("meterSegments", () => {
  it("acende metade do medidor em 50", () => {
    expect(meterSegments(-20)).toBe(METER_SEGMENTS / 2);
  });
  it("conta nos segmentos do medidor que tiver", () => {
    expect(meterSegments(toLufs(50), 100)).toBe(50);
    expect(meterSegments(toLufs(87), 100)).toBe(87);
  });
  it("limita a escala nas pontas", () => {
    expect(meterSegments(-80)).toBe(0);
    expect(meterSegments(10)).toBe(METER_SEGMENTS);
  });
});

describe("as teclas do volume de um jogo", () => {
  const stops = gameStops(-12, toLufs(47), GAME_STEP.wide);
  const next = (level: number, way: "lower" | "higher") =>
    neighborStop(stops, toLufs(level) - toLufs(47), way)?.level;

  it("vão para o múltiplo de 5 ao lado, mesmo saindo de um número no meio", () => {
    expect([next(43, "lower"), next(43, "higher")]).toEqual([40, 45]);
    expect([next(45, "lower"), next(45, "higher")]).toEqual([40, 47]);
  });
  it("param nas pontas", () => {
    expect(next(10, "lower")).toBeUndefined();
    expect(neighborStop(stops, stops.at(-1)?.adjustmentDb ?? 0, "higher")).toBeUndefined();
  });
});

describe("o que segura o volume de um jogo na ponta", () => {
  const limit = (loudness: number, reference: number, way: "lower" | "higher") =>
    limitOf(gameStops(loudness, reference, GAME_STEP.fine), loudness, way);

  it("é o volume original, quando o ajuste chega até ele", () => {
    expect(limit(-12, toLufs(47), "higher")).toBe("original");
    expect(limit(-40, toLufs(47), "higher")).toBe("original");
  });
  it("é o fim do ajuste, num jogo alto demais para voltar ao original", () => {
    expect(limit(-5, -40, "higher")).toBe("highest");
  });
  it("é o mínimo do ajuste, para baixo", () => {
    expect(limit(-12, toLufs(47), "lower")).toBe("lowest");
  });
});

describe("arrastar o volume de um jogo", () => {
  it("encaixa na parada mais próxima", () => {
    const stops = [20, 25, 30].map((level) => ({ level, adjustmentDb: level - 30 }));
    expect(nearestStop(stops, 26)?.level).toBe(25);
    expect(nearestStop(stops, 2)?.level).toBe(20);
    expect(nearestStop(stops, 99)?.level).toBe(30);
    expect(nearestStop([], 26)).toBeUndefined();
  });
  it("reconhece o mesmo ajuste, apesar do arredondamento", () => {
    expect(isSameAdjustment(-4.21, -4.2)).toBe(true);
    expect(isSameAdjustment(-4.3, -4.2)).toBe(false);
  });
  it("um ajuste só conta se muda o número que o jogador vê", () => {
    const game = (loudnessLufs: number | null, adjustmentDb: number) => ({ loudnessLufs, adjustmentDb });
    expect(isAdjusted(game(-12, -4), -20)).toBe(true);
    expect(isAdjusted(game(-12, 0.01), -20)).toBe(false);
    expect(isAdjusted(game(null, -4), -20)).toBe(false);
  });
  it("um ajuste para cima deixa de contar quando o jogo já toca no original", () => {
    const unravel = { loudnessLufs: -32, adjustmentDb: 1.2 };
    expect(isAdjusted(unravel, toLufs(20))).toBe(true);
    expect(isAdjusted(unravel, toLufs(22))).toBe(false);
  });
});

describe("sessionLevels", () => {
  it("usa o medidor ao vivo do próprio jogo", () => {
    const frame = { session: 2, inputLufs: -14, outputLufs: -18 };
    expect(sessionLevels(session, frame)).toEqual({ inputLufs: -14, outputLufs: -18 });
  });
  it("mostra o volume conhecido enquanto o medidor não chega ou é de outro jogo", () => {
    expect(sessionLevels(session, null)).toEqual({ inputLufs: -17, outputLufs: -21 });
    expect(sessionLevels(session, { session: 1, inputLufs: -9, outputLufs: -9 })).toEqual({ inputLufs: -17, outputLufs: -21 });
  });
  it("mostra silêncio para um jogo que ninguém mediu", () => {
    const { inputLufs, outputLufs } = sessionLevels({ ...session, loudnessLufs: null }, null);
    expect([meterSegments(inputLufs), meterSegments(outputLufs)]).toEqual([0, 0]);
  });
});

describe("a primeira abertura", () => {
  it("um jogo alto demais abre bem mais baixo, e depois vai para o volume do jogador", () => {
    expect(firstOpeningExample(-12, -20.893)).toEqual({ original: 87, opening: 38, measured: 47 });
  });
  it("a proteção leve ainda passa do volume padrão, e a forte fica bem abaixo", () => {
    expect(firstOpeningExample(-6, -20).opening).toBe(57);
    expect(firstOpeningExample(-20, -20).opening).toBe(22);
  });
  it("quem ouve ainda mais alto que o exemplo acaba no volume dele", () => {
    expect(firstOpeningExample(-12, toLufs(90)).measured).toBe(87);
  });
});
