// Dados de exemplo para desenvolver a interface no navegador, sem o motor.
// Nunca são mostrados no app de verdade: lá, tudo vem do motor pelo IPC.

import type { Library, LibraryGame, MeterFrame, Settings, Snapshot } from "./protocol";

const hour = 60 * 60 * 1000;

const settings: Settings = {
  mode: "againstJumpScares",
  jumpScareMarginDb: 4,
  blindShieldDb: -12,
  launchNotice: true,
  startWithWindows: true,
};

/** Com `?sem-steam` na URL, simula um PC sem a Steam: nenhum jogo aberto nem reconhecido. */
export function sampleSnapshot(now: number, withoutSteam = false): Snapshot {
  if (withoutSteam) return { referenceLufs: -21, pausedUntilMs: null, sessions: [], recent: [], steamGames: 0, settings };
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
    settings,
  };
}

/** A biblioteca de exemplo: os mesmos jogos do painel e alguns nunca abertos. */
export function sampleLibrary(now: number, withoutSteam = false): Library {
  if (withoutSteam) return { games: [] };
  const day = 24 * hour;
  const game = (overrides: Partial<LibraryGame> & Pick<LibraryGame, "game" | "title">): LibraryGame => ({
    ignored: false,
    loudnessLufs: null,
    gainDb: null,
    adjustmentDb: 0,
    source: { kind: "unknown" },
    lastSeenMs: null,
    cover: null,
    ...overrides,
  });
  return {
    games: [
      game({ game: "steam:359550", title: "Tom Clancy's Rainbow Six Siege", loudnessLufs: -12.4, gainDb: -8.6, source: { kind: "community", measurements: 2418 }, lastSeenMs: now }),
      game({ game: "steam:1422450", title: "Deadlock", loudnessLufs: -16, gainDb: -5, source: { kind: "measured" }, lastSeenMs: now - 26 * hour }),
      game({ game: "steam:304390", title: "FOR HONOR", loudnessLufs: -19.8, gainDb: -1.2, adjustmentDb: 0, source: { kind: "measured" }, lastSeenMs: now - 3 * day }),
      game({ game: "steam:2661300", title: "Grounded 2", loudnessLufs: -24.5, gainDb: 0, source: { kind: "community", measurements: 312 }, lastSeenMs: now - 5 * day }),
      game({ game: "steam:21690", title: "Resident Evil 5", lastSeenMs: now - 6 * day }),
      game({ game: "steam:730", title: "Counter-Strike 2" }),
      game({ game: "steam:1245620", title: "ELDEN RING" }),
      game({ game: "steam:553850", title: "HELLDIVERS™ 2" }),
      game({ game: "steam:1145350", title: "Hades II" }),
      game({ game: "steam:1326470", title: "Sons Of The Forest" }),
      game({ game: "steam:815370", title: "Green Hell" }),
      game({ game: "steam:1812620", title: "DSX", ignored: true, lastSeenMs: now - 2 * day }),
    ],
  };
}

/** Um quadro do medidor que oscila como um jogo de verdade. */
export function sampleMeter(session: number, gainDb: number, t: number): MeterFrame {
  const input = -12.4 + 1.6 * Math.sin(t / 310) + 0.9 * Math.sin(t / 97);
  return { session, inputLufs: input, outputLufs: input + gainDb };
}
