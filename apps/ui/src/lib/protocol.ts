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

export type ModeView = "againstJumpScares" | "levelAll";

export interface Settings {
  mode: ModeView;
  /** Quanto acima da referência o modo "Contra susto" deixa um jogo tocar. */
  jumpScareMarginDb: number;
  /** O ganho de um jogo enquanto o Stapes o mede pela primeira vez. */
  blindShieldDb: number;
  launchNotice: boolean;
  startWithWindows: boolean;
}

export interface Snapshot {
  referenceLufs: number;
  pausedUntilMs: number | null;
  sessions: SessionView[];
  recent: RecentGame[];
  /** Quantos jogos da Steam o motor reconhece. Zero: a Steam não foi encontrada. */
  steamGames: number;
  settings: Settings;
}

export interface LibraryGame {
  game: GameKey;
  title: string;
  /** O jogador pediu para o Stapes deixar este jogo em paz. */
  ignored: boolean;
  /** O volume conhecido do jogo, medido aqui ou da comunidade. */
  loudnessLufs: number | null;
  /** O ganho em que o Stapes toca o jogo, quando o volume é conhecido. */
  gainDb: number | null;
  /** O ajuste fino do jogador, já incluído em `gainDb`. */
  adjustmentDb: number;
  source: ProfileSource;
  /** Quando o Stapes viu o jogo tocar pela última vez. `null`: nunca aberto. */
  lastSeenMs: number | null;
  /** Caminho local da arte da biblioteca Steam, se a Steam tem uma em cache. */
  cover: string | null;
}

export interface Library {
  games: LibraryGame[];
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
  | ({ type: "gameOpened" } & SessionView)
  | { type: "showMain" }
  | ({ type: "library" } & Library);

export type ToEngine =
  | { type: "hello"; protocol: number }
  | { type: "watchMeters"; enabled: boolean }
  | { type: "watchLibrary"; enabled: boolean }
  | { type: "setReference"; lufs: number }
  | { type: "setMode"; mode: ModeView }
  | { type: "setBlindShield"; db: number }
  | { type: "setLaunchNotice"; enabled: boolean }
  | { type: "setStartWithWindows"; enabled: boolean }
  | { type: "setAdjustment"; game: GameKey; db: number }
  | { type: "remeasure"; game: GameKey }
  | { type: "ignore"; game: GameKey }
  | { type: "unignore"; game: GameKey }
  | { type: "pause"; minutes: number }
  | { type: "resume" };
