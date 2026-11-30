// O contrato com o motor, espelho de `crates/stapes-ipc`.
// Qualquer mudança aqui acompanha uma mudança lá e, se for incompatível, sobe PROTOCOL_VERSION.

export const PROTOCOL_VERSION = 1;

/** Chave estável de um jogo: `steam:<appid>` ou `exe:<nome>`. */
export type GameKey = string;

export type SessionState =
  | { kind: "protecting" }
  | { kind: "measuring"; elapsedMs: number }
  | { kind: "adjusting" }
  | { kind: "ignored" }
  | { kind: "paused" };

export type ProfileSource =
  | { kind: "community"; measurements: number }
  | { kind: "measured" }
  | { kind: "adjusted" }
  | { kind: "unknown" };

export interface SessionView {
  id: number;
  game: GameKey;
  title: string;
  state: SessionState;
  gainDb: number;
  /** O ajuste fino do jogador, já incluído em `gainDb`. */
  adjustmentDb: number;
  loudnessLufs: number | null;
  source: ProfileSource;
}

export interface RecentGame {
  game: GameKey;
  title: string;
  gainDb: number;
  source: ProfileSource;
  /** Quando o jogo foi visto pela última vez, em milissegundos Unix. */
  lastSeenMs: number;
}

export interface Snapshot {
  referenceLufs: number;
  pausedUntilMs: number | null;
  sessions: SessionView[];
  recent: RecentGame[];
  /** Quantos jogos da Steam o motor reconhece. Zero: a Steam não foi encontrada. */
  steamGames: number;
}

export interface MeterFrame {
  session: number;
  inputLufs: number;
  outputLufs: number;
}

export type ToUi =
  | { type: "hello"; protocol: number; engineVersion: string }
  | ({ type: "snapshot" } & Snapshot)
  | ({ type: "sessionChanged" } & SessionView)
  | { type: "sessionEnded"; session: number }
  | ({ type: "meter" } & MeterFrame)
  | { type: "showPanel" }
  | ({ type: "gameOpened" } & SessionView);

export type ToEngine =
  | { type: "hello"; protocol: number }
  | { type: "watchMeters"; enabled: boolean }
  | { type: "setReference"; lufs: number }
  | { type: "setAdjustment"; game: GameKey; db: number }
  | { type: "remeasure"; game: GameKey }
  | { type: "ignore"; game: GameKey }
  | { type: "unignore"; game: GameKey }
  | { type: "pause"; minutes: number }
  | { type: "resume" };
