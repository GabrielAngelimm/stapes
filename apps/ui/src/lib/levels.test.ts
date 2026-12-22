import { describe, expect, it } from "vitest";

import policy from "../../../../crates/stapes-core/src/policy.rs?raw";
import {
  ADJUSTMENT,
  DEFAULT_REFERENCE,
  FIRST_OPENING,
  YOUR_VOLUME,
  automaticLevel,
  clampTo,
  firstOpening,
  firstOpeningExample,
  gainFor,
  gameStops,
  gameVolume,
  knownSound,
  levelAfter,
  levelOf,
  limitOf,
  liveSound,
  measuredGames,
  meterSegments,
  nearestStop,
  settledVolume,
  standingOf,
  stopAfter,
  toLevel,
  toLufs,
  type Step,
  type Way,
} from "./levels";
import type { SessionView } from "./protocol";

/** "Seu volume" em 47, como nos exemplos do ADR 0012. */
const REFERENCE = toLufs(47);

describe("os limites são os do motor", () => {
  /** O número de uma constante de `policy.rs`. */
  const limit = (constant: string) => Number(new RegExp(`const ${constant}\\b.*?new\\((.*?)\\)`).exec(policy)?.[1]);

  it("no volume do jogador", () => {
    const accepted = { min: limit("MIN: Lufs"), max: limit("MAX: Lufs") };
    for (const level of [YOUR_VOLUME.min, YOUR_VOLUME.max]) {
      expect(clampTo(accepted, toLufs(level))).toBe(toLufs(level));
    }
    expect(DEFAULT_REFERENCE).toBe(limit("DEFAULT: Self"));
  });
  it("no ajuste de um jogo, e em quanto ele pode ser baixado", () => {
    expect(ADJUSTMENT).toEqual({ min: limit("MIN: Decibels"), max: limit("MAX: Decibels") });
    expect(gainFor(0, 0, -100)).toBe(limit("DEFAULT_FLOOR"));
  });
  it("em cada proteção da primeira vez", () => {
    const accepted = { min: limit("MAX_BLIND_SHIELD"), max: limit("MIN_BLIND_SHIELD") };
    for (const { db } of FIRST_OPENING) expect(clampTo(accepted, db)).toBe(db);
  });
});

describe("a escala do jogador", () => {
  it("dá aos jogos de verdade os números do ADR 0012", () => {
    const games = { unravel: -32, forHonor: -27, residentEvil: -20.1, rainbowSix: -17.5, veryLoud: -12 };
    expect(Object.values(games).map(levelOf)).toEqual([22, 31, 50, 59, 87]);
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
});

describe("seu volume", () => {
  it("fica entre 20 e 90", () => {
    expect([12, 47, 99].map((level) => clampTo(YOUR_VOLUME, level))).toEqual([20, 47, 90]);
  });
  it("anda de 1 em 1, de 5 em 5 ou até a ponta, sem passar dela", () => {
    expect(levelAfter(47, { way: "higher", stride: "fine" })).toBe(48);
    expect(levelAfter(47, { way: "lower", stride: "wide" })).toBe(42);
    expect(levelAfter(88, { way: "higher", stride: "wide" })).toBe(90);
    expect(levelAfter(47, { way: "lower", stride: "end" })).toBe(20);
    expect(levelAfter(47, { way: "higher", stride: "end" })).toBe(90);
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

describe("gainFor, a mesma conta do motor", () => {
  it("baixa o jogo mais alto e deixa o mais baixo como está", () => {
    expect(gainFor(-12, 0, -20)).toBe(-8);
    expect(gainFor(-32, 0, -20)).toBe(0);
  });
  it("nunca passa do volume original, nem com ajuste", () => {
    expect(gainFor(-12, 20, -20)).toBe(0);
    expect(gainFor(-32, 3, -20)).toBe(0);
  });
  it("conta o ajuste a partir do volume que o jogo teria sozinho", () => {
    expect(gainFor(-32, -3, -20)).toBe(-3);
    expect(gainFor(-12, -3, -20)).toBe(-11);
  });
  it("nunca baixa tanto que o jogo pareça mudo", () => {
    expect(gainFor(-8, -24, -34)).toBe(-40);
    expect(gainFor(10, 6, -34)).toBe(-34);
  });
});

describe("como um jogo medido fica", () => {
  const standing = (loudnessLufs: number, adjustmentDb = 0, reference = -20) =>
    standingOf({ loudnessLufs, adjustmentDb }, reference);

  it("separa o baixado do que já é mais baixo e do que está no volume do jogador", () => {
    expect(standing(-12)).toBe("lowered");
    expect(standing(-32)).toBe("quieter");
    expect(standing(-20)).toBe("same");
    expect(standing(-19.95)).toBe("same");
  });
  it("um ajuste só conta se muda o número que o jogador vê", () => {
    expect(standing(-12, -4)).toBe("adjusted");
    expect(standing(-12, 0.01)).toBe("lowered");
  });
  it("um ajuste para cima deixa de contar quando o jogo já toca no original", () => {
    expect(standing(-32, 1.2, toLufs(20))).toBe("adjusted");
    expect(standing(-32, 1.2, toLufs(22))).toBe("same");
  });
  it("diz em que número ele tocaria sem o ajuste", () => {
    expect(automaticLevel(-12, REFERENCE)).toBe(47);
    expect(automaticLevel(-32, REFERENCE)).toBe(22);
  });
});

describe("settledVolume", () => {
  const game = { loudnessLufs: -12, adjustmentDb: 0, ignored: false };

  it("é onde o jogo vai ficar, mesmo que o som ainda esteja descendo", () => {
    expect(settledVolume(game, REFERENCE)).toEqual({ original: 87, playing: 47, lowered: true });
    expect(settledVolume({ ...game, adjustmentDb: toLufs(60) - REFERENCE }, REFERENCE).playing).toBe(60);
  });
  it("sem proteção, é o original", () => {
    expect(settledVolume({ ...game, ignored: true }, REFERENCE)).toEqual({ original: 87, playing: 87, lowered: false });
  });
});

describe("measuredGames", () => {
  it("lista só os medidos, do mais alto ao mais baixo", () => {
    const game = (title: string, loudnessLufs: number | null, isGame = true) => ({ title, loudnessLufs, isGame });
    const listed = measuredGames([game("baixo", -32), game("novo", null), game("alto", -12), game("programa", -9, false)]);
    expect(listed.map(({ title }) => title)).toEqual(["alto", "baixo"]);
  });
});

describe("as paradas do volume de um jogo", () => {
  const levels = (loudness: number, reference: number) => gameStops(loudness, reference).map((stop) => stop.level);

  it("são todos os números até o original, e nunca além dele", () => {
    expect(levels(-32, -20)).toEqual(Array.from({ length: 18 }, (_, index) => index + 5));
    expect(levels(-12, REFERENCE).at(-1)).toBe(87);
  });
  it("têm ajuste zero no volume que o jogo teria sozinho", () => {
    expect(gameStops(-12, REFERENCE).find((stop) => stop.level === 47)?.adjustmentDb).toBe(0);
    expect(gameStops(-32, REFERENCE).find((stop) => stop.level === 22)?.adjustmentDb).toBe(0);
  });
  it("põem o jogo no número escolhido", () => {
    for (const [loudness, reference] of [[-12, REFERENCE], [-8, -34], [-32, -20]] as const) {
      for (const { level, adjustmentDb } of gameStops(loudness, reference)) {
        const gainDb = gainFor(loudness, adjustmentDb, reference);
        expect(gameVolume({ loudnessLufs: loudness, gainDb })?.playing).toBe(level);
      }
    }
  });
});

describe("os passos do volume de um jogo", () => {
  const stops = gameStops(-12, REFERENCE);
  const from = (level: number, way: Way, stride: Step["stride"]) =>
    stopAfter(stops, toLufs(level) - REFERENCE, { way, stride })?.level;

  it("o largo vai para o múltiplo de 5 ao lado, mesmo saindo de um número no meio", () => {
    expect([from(43, "lower", "wide"), from(43, "higher", "wide")]).toEqual([40, 45]);
  });
  it("o largo também para no volume que o jogo teria sozinho, e no original", () => {
    expect([from(45, "higher", "wide"), from(47, "higher", "wide")]).toEqual([47, 50]);
    expect([from(85, "higher", "wide"), from(10, "lower", "wide")]).toEqual([87, 9]);
  });
  it("o fino anda de um em um, e o último vai até a ponta", () => {
    expect([from(47, "lower", "fine"), from(47, "higher", "fine")]).toEqual([46, 48]);
    expect([from(47, "lower", "end"), from(47, "higher", "end")]).toEqual([9, 87]);
  });
  it("não há passo além da ponta", () => {
    for (const stride of ["fine", "wide", "end"] as const) {
      expect(from(9, "lower", stride)).toBeUndefined();
      expect(from(87, "higher", stride)).toBeUndefined();
    }
  });
  it("um ajuste que ficou além da ponta parte dela, e o primeiro passo já muda o volume", () => {
    expect(stopAfter(stops, -60, { way: "higher", stride: "fine" })?.level).toBe(10);
    expect(stopAfter(stops, -60, { way: "lower", stride: "fine" })).toBeUndefined();
    expect(stopAfter(stops, 60, { way: "lower", stride: "fine" })?.level).toBe(86);
  });
  it("um jogo sem paradas não anda", () => {
    expect(stopAfter([], 0, { way: "higher", stride: "fine" })).toBeUndefined();
  });
});

describe("o que segura o volume de um jogo na ponta", () => {
  const limit = (loudness: number, reference: number, way: Way) =>
    limitOf(gameStops(loudness, reference), loudness, way);

  it("é o volume original, quando o ajuste chega até ele", () => {
    expect(limit(-12, REFERENCE, "higher")).toBe("original");
    expect(limit(-40, REFERENCE, "higher")).toBe("original");
  });
  it("é o fim do ajuste, num jogo alto demais para voltar ao original", () => {
    expect(limit(-5, -34, "higher")).toBe("highest");
  });
  it("é o mínimo do ajuste, para baixo", () => {
    expect(limit(-12, REFERENCE, "lower")).toBe("lowest");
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
});

describe("a primeira abertura", () => {
  it("escolhe a opção mais próxima do que está guardado", () => {
    expect(firstOpening(-12).label).toBe("Médio");
    expect(firstOpening(-18).label).toBe("Forte");
    expect(firstOpening(-7).label).toBe("Leve");
  });
  it("um jogo alto demais abre bem mais baixo, e depois vai para o volume do jogador", () => {
    expect(firstOpeningExample(-12, REFERENCE)).toEqual({ original: 87, opening: 38, measured: 47 });
  });
  it("a proteção leve ainda passa do volume padrão, e a forte fica bem abaixo", () => {
    expect(firstOpeningExample(-6, -20).opening).toBe(57);
    expect(firstOpeningExample(-20, -20).opening).toBe(22);
  });
  it("quem ouve ainda mais alto que o exemplo acaba no volume dele", () => {
    expect(firstOpeningExample(-12, toLufs(90)).measured).toBe(87);
  });
});

describe("o medidor", () => {
  const session = { id: 2, loudnessLufs: -17, gainDb: -4 } as SessionView;

  it("acende na proporção do volume, sem passar das pontas", () => {
    expect(meterSegments(-20, 40)).toBe(20);
    expect(meterSegments(toLufs(87), 100)).toBe(87);
    expect(meterSegments(10, 40)).toBe(40);
  });
  it("em silêncio não acende nada, por mais que o Stapes baixe o jogo", () => {
    for (const lufs of [-70, -82, -Infinity]) {
      expect(meterSegments(lufs, 40)).toBe(0);
      expect(levelOf(lufs)).toBe(0);
    }
  });
  it("só mostra o som do próprio jogo", () => {
    const frame = { session: 2, inputLufs: -14, outputLufs: -18 };
    expect(liveSound(session, frame)).toBe(frame);
    expect(liveSound(session, { ...frame, session: 1 })).toBeNull();
    expect(liveSound(session, null)).toBeNull();
  });
  it("sem o som de agora, mostra o volume conhecido, e nada de um jogo que ninguém mediu", () => {
    expect(knownSound(session)).toEqual({ inputLufs: -17, outputLufs: -21 });
    expect(knownSound({ loudnessLufs: null, gainDb: -12 })).toBeNull();
  });
});
