import { describe, expect, it } from "vitest";

import { waveOf } from "./wave";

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
