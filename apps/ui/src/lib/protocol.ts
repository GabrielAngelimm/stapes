// O contrato com o motor, espelho de `crates/stapes-ipc`: só as mensagens que chegam às telas ou saem delas.
// Abrir a janela principal, ligar os medidores e fechar tudo são assunto da parte Rust da interface.
// Qualquer mudança aqui acompanha uma mudança lá e, se for incompatível, sobe PROTOCOL_VERSION. O motor escreve
// um exemplo de cada mensagem em `protocol.samples.ts`, que só compila se os dois lados concordam.

export const PROTOCOL_VERSION = 8;

/** Chave estável de um jogo: `steam:<appid>` ou `exe:<nome>`. */
export type GameKey = string;

export type SessionState =
  | { kind: "protecting" }
  /** Quanto som de verdade o Stapes já ouviu. Telas de carregamento e silêncio não contam. */
  | { kind: "measuring"; heardSeconds: number; neededSeconds: number }
  /** O jogador desligou a proteção deste jogo, e o Stapes não mexe nele. */
  | { kind: "ignored" };

/** Imagens da biblioteca Steam que já estão neste PC. */
export interface GameArt {
  /** A capa vertical. */
  cover: string | null;
  /** A arte larga, com o logotipo do jogo. */
  banner: string | null;
  /** A arte de tela cheia, sem o logotipo. */
  hero: string | null;
}

export interface SessionView {
  id: number;
  game: GameKey;
  title: string;
  state: SessionState;
  gainDb: number;
  /** O ajuste fino do jogador, já incluído em `gainDb`. */
  adjustmentDb: number;
  /** O volume do jogo, depois de medido. */
  loudnessLufs: number | null;
  art: GameArt;
}

export interface RecentGame {
  game: GameKey;
  title: string;
  loudnessLufs: number | null;
  /** O ganho em que o Stapes toca o jogo, quando o volume é conhecido. */
  gainDb: number | null;
  /** Quando o jogo foi visto pela última vez, em milissegundos Unix. */
  lastSeenMs: number;
  art: GameArt;
}

export interface Settings {
  /** O jogador escolheu o volume dele, ou ainda vale o padrão? */
  referenceChosen: boolean;
  /** O ganho de um jogo enquanto o Stapes o mede pela primeira vez. */
  blindShieldDb: number;
  launchNotice: boolean;
  startWithWindows: boolean;
}

export interface Snapshot {
  /** "Seu volume": o mais alto que um jogo pode tocar. */
  referenceLufs: number;
  /** Os jogos abertos agora. Quem mostra só um mostra o primeiro. */
  sessions: SessionView[];
  recent: RecentGame[];
  /** Quantos jogos da Steam o motor reconhece. Zero: a Steam não foi encontrada. */
  steamGames: number;
  settings: Settings;
}

export interface LibraryGame {
  game: GameKey;
  title: string;
  /** Um programa que o jogador disse que não é jogo só está aqui para poder voltar. */
  isGame: boolean;
  /** O jogador desligou a proteção deste jogo. */
  ignored: boolean;
  loudnessLufs: number | null;
  /** O ganho em que o Stapes toca o jogo, quando o volume é conhecido. */
  gainDb: number | null;
  /** O ajuste fino do jogador, já incluído em `gainDb`. */
  adjustmentDb: number;
  /** Quando o Stapes viu o jogo tocar pela última vez. `null`: nunca aberto. */
  lastSeenMs: number | null;
  art: GameArt;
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
  | ({ type: "meter" } & MeterFrame)
  | { type: "showPanel" }
  | ({ type: "gameOpened" } & SessionView)
  | ({ type: "library" } & Library);

export type ToEngine =
  | { type: "hello"; protocol: number }
  | { type: "setReference"; lufs: number }
  | { type: "setBlindShield"; db: number }
  | { type: "setLaunchNotice"; enabled: boolean }
  | { type: "setStartWithWindows"; enabled: boolean }
  | { type: "setAdjustment"; game: GameKey; db: number }
  | { type: "remeasure"; game: GameKey }
  | { type: "ignore"; game: GameKey }
  | { type: "protect"; game: GameKey }
  | { type: "notAGame"; game: GameKey }
  | { type: "isAGame"; game: GameKey };
