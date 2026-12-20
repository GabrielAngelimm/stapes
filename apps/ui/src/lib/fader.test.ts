import { describe, expect, it } from "vitest";

import { stepOfKey } from "./fader";

describe("stepOfKey", () => {
  it("anda de um em um com as setas, e mais com as páginas", () => {
    expect(stepOfKey("ArrowRight")).toEqual({ way: "higher", stride: "fine" });
    expect(stepOfKey("ArrowDown")).toEqual({ way: "lower", stride: "fine" });
    expect(stepOfKey("PageUp")).toEqual({ way: "higher", stride: "wide" });
  });

  it("vai até as pontas com Home e End", () => {
    expect(stepOfKey("Home")).toEqual({ way: "lower", stride: "end" });
    expect(stepOfKey("End")).toEqual({ way: "higher", stride: "end" });
  });

  it("deixa as outras teclas para quem está em volta", () => {
    expect(stepOfKey("Escape")).toBeNull();
    expect(stepOfKey("Tab")).toBeNull();
  });
});
