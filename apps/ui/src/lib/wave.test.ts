import { describe, expect, it } from "vitest";

import { HALF, drawWave, waveOf } from "./wave";

describe("waveOf", () => {
  it("draws nothing before the card knows its width", () => {
    expect(waveOf(0)).toEqual([]);
  });

  it("starts almost silent, then gets as loud as the game goes", () => {
    const wave = waveOf(100);
    expect(wave).toHaveLength(100);
    expect(Math.max(...wave.slice(0, 5))).toBeLessThan(0.1);
    expect(Math.max(...wave)).toBe(1);
  });

  it("keeps every bar visible and inside the card", () => {
    for (const bar of waveOf(140)) {
      expect(bar).toBeGreaterThan(0);
      expect(bar).toBeLessThanOrEqual(1);
    }
  });
});

describe("drawWave", () => {
  it("draws only what is heard when nothing is taken away", () => {
    expect(drawWave([1], () => 1)).toEqual({ heard: `M2.5 -${HALF}.0V${HALF}.0`, cut: "" });
  });

  it("puts what is taken away at both ends of the bar", () => {
    const { heard, cut } = drawWave([1], () => 0.5);
    expect(heard).toBe(`M2.5 -${HALF / 2}.0V${HALF / 2}.0`);
    expect(cut.match(/M/g)).toHaveLength(2);
    expect(cut).toContain(`-${HALF}.0`);
  });

  it("leaves a bar whole when the ends would not fit", () => {
    expect(drawWave([0.02], () => 0.5).cut).toBe("");
  });
});
