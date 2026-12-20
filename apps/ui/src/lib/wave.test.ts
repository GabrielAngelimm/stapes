import { describe, expect, it } from "vitest";

import { HALF, PITCH, drawBars, silentBars, waveOf } from "./wave";

describe("waveOf", () => {
  it("não desenha nada antes de o cartão saber a largura dele", () => {
    expect(waveOf(0)).toEqual([]);
    expect(drawBars([])).toBe("");
  });

  it("começa em silêncio, e o primeiro som é o mais alto", () => {
    const wave = waveOf(100);
    const silent = silentBars(wave);
    expect(wave).toHaveLength(100);
    expect(silent).toBeGreaterThan(0);
    expect(Math.max(...wave.slice(0, silent))).toBeLessThan(0.1);
    expect(wave.indexOf(1)).toBeGreaterThanOrEqual(silent);
    expect(wave.indexOf(1)).toBeLessThan(silent + 5);
  });

  it("mantém toda barra visível e dentro do cartão", () => {
    for (const bar of waveOf(140)) {
      expect(bar).toBeGreaterThan(0);
      expect(bar).toBeLessThanOrEqual(1);
    }
  });
});

describe("drawBars", () => {
  it("desenha cada barra centrada na linha do meio", () => {
    expect(drawBars([1])).toBe(`M${PITCH / 2} -${HALF}.0v${2 * HALF}.0`);
  });

  it("um trecho fica no lugar dele na onda inteira", () => {
    const wave = waveOf(20);
    expect(drawBars(wave, 0, 4) + drawBars(wave, 4)).toBe(drawBars(wave));
  });
});
