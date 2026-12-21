import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { LimitNote, NOTE_MS } from "./limit-note.svelte";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

describe("o aviso de que o volume não vai além", () => {
  it("fica enquanto o jogador insiste e some um tempo depois", () => {
    const note = new LimitNote();
    note.light("lowest");
    vi.advanceTimersByTime(10 * NOTE_MS);
    expect(note.shown?.why).toBe("lowest");
    note.leaveSoon();
    vi.advanceTimersByTime(NOTE_MS - 1);
    expect(note.shown?.why).toBe("lowest");
    vi.advanceTimersByTime(1);
    expect(note.shown).toBeNull();
  });

  it("acende de novo a cada tentativa, e o tempo conta da última", () => {
    const note = new LimitNote();
    note.light("original");
    note.leaveSoon();
    vi.advanceTimersByTime(NOTE_MS - 1);
    const first = note.shown?.attempt;
    note.light("original");
    note.leaveSoon();
    vi.advanceTimersByTime(NOTE_MS - 1);
    expect(note.shown?.attempt).not.toBe(first);
    vi.advanceTimersByTime(1);
    expect(note.shown).toBeNull();
  });

  it("some na hora quando o volume volta a andar", () => {
    const note = new LimitNote();
    note.light("highest");
    note.leaveSoon();
    note.clear();
    expect(note.shown).toBeNull();
  });
});
