import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { Optimistic } from "./optimistic.svelte";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

describe("uma escolha que o motor guarda", () => {
  it("vale na hora, antes de o motor responder", () => {
    let stored = 47;
    const volume = new Optimistic(() => stored);
    volume.choose(60);
    expect(volume.current).toBe(60);
    expect(volume.pending).toBe(true);
    stored = 60;
    vi.advanceTimersByTime(1500);
    expect(volume).toMatchObject({ current: 60, pending: false });
  });

  it("volta ao que está guardado, se o motor não a aceitou", () => {
    const volume = new Optimistic(() => 47);
    volume.choose(60);
    vi.advanceTimersByTime(1499);
    expect(volume.current).toBe(60);
    vi.advanceTimersByTime(1);
    expect(volume.current).toBe(47);
  });

  it("conta o prazo a partir da última de várias seguidas", () => {
    const volume = new Optimistic(() => 47);
    volume.choose(50);
    vi.advanceTimersByTime(1000);
    volume.choose(55);
    vi.advanceTimersByTime(1000);
    expect(volume.current).toBe(55);
  });

  it("um arrasto logo depois de um clique não volta sozinho no meio do caminho", () => {
    const volume = new Optimistic(() => 47);
    volume.choose(60);
    vi.advanceTimersByTime(1000);
    volume.hold(70);
    vi.advanceTimersByTime(1000);
    expect(volume).toMatchObject({ current: 70, held: true });
  });

  it("fica na mão do jogador enquanto ele arrasta, e volta se algo a tira dele", () => {
    const volume = new Optimistic(() => 47);
    volume.hold(70);
    vi.advanceTimersByTime(60_000);
    expect(volume).toMatchObject({ current: 70, held: true, pending: true });
    volume.release();
    expect(volume).toMatchObject({ current: 47, held: false, pending: false });
  });
});
