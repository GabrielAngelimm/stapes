// Dados de exemplo para desenvolver a interface no navegador, sem o motor.
// Nunca são mostrados no app de verdade: lá, tudo vem do motor pelo IPC.

import type { MeterFrame, Snapshot } from "./protocol";

const hour = 60 * 60 * 1000;

/** Com `?sem-steam` na URL, simula um PC sem a Steam: nenhum jogo aberto nem reconhecido. */
export function sampleSnapshot(now: number, withoutSteam = false): Snapshot {
  if (withoutSteam) return { referenceLufs: -21, pausedUntilMs: null, sessions: [], recent: [], steamGames: 0 };
  return {
    referenceLufs: -21,
    pausedUntilMs: null,
    sessions: [
      {
        id: 1,
        game: "steam:359550",
        title: "Tom Clancy's Rainbow Six Siege",
        state: { kind: "protecting" },
        gainDb: -8.6,
        adjustmentDb: 0,
        loudnessLufs: -12.4,
        source: { kind: "community", measurements: 2418 },
      },
    ],
    recent: [
      { game: "steam:1422450", title: "Deadlock", gainDb: -5, source: { kind: "measured" }, lastSeenMs: now - 26 * hour },
      { game: "steam:304390", title: "FOR HONOR", gainDb: -1.2, source: { kind: "adjusted" }, lastSeenMs: now - 3 * 24 * hour },
      { game: "steam:2661300", title: "Grounded 2", gainDb: 0, source: { kind: "community", measurements: 312 }, lastSeenMs: now - 5 * 24 * hour },
    ],
    steamGames: 12,
  };
}

/** Um quadro do medidor que oscila como um jogo de verdade. */
export function sampleMeter(session: number, gainDb: number, t: number): MeterFrame {
  const input = -12.4 + 1.6 * Math.sin(t / 310) + 0.9 * Math.sin(t / 97);
  return { session, inputLufs: input, outputLufs: input + gainDb };
}
