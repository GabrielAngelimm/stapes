// Um jogo como as telas o mostram: o que o Stapes sabe dele e, se está aberto, o que acontece agora.

import { gainFor } from "./levels";
import type { GameArt, GameKey, LibraryGame, SessionState, SessionView } from "./protocol";

export interface Game {
  game: GameKey;
  title: string;
  art: GameArt;
  /** Um programa que não é jogo só pode voltar a ser um. */
  isGame: boolean;
  /** O jogador desligou a proteção dele. */
  ignored: boolean;
  /** O volume que ele tem sozinho, ou `null` enquanto ninguém o mediu. */
  loudnessLufs: number | null;
  /** O que o Stapes tira dele. */
  gainDb: number;
  /** O ajuste fino do jogador, já incluído em `gainDb`. */
  adjustmentDb: number;
  /** Está aberto agora, então o que muda vale na hora. */
  playing: boolean;
  /** Quanto dele o Stapes já ouviu, enquanto o mede. */
  measuring: Extract<SessionState, { kind: "measuring" }> | null;
  /**
   * O volume de agora vale só até o jogo fechar, e na próxima vez ele é medido: o jogador pediu "Medir de novo", ou
   * até aqui ele só tocou baixo demais para a medição valer.
   */
  remeasuresNextTime: boolean;
}

/** Um jogo da biblioteca, aberto ou não. */
export interface LibraryEntry extends Game {
  /** Quando o Stapes o viu tocar pela última vez. `null`: nunca. */
  lastSeenMs: number | null;
}

/** O jogo de uma sessão aberta. */
export function openGame({ game, title, art, state, loudnessLufs, gainDb, adjustmentDb }: SessionView): Game {
  return {
    game,
    title,
    art,
    isGame: true,
    ignored: state.kind === "ignored",
    loudnessLufs,
    gainDb,
    adjustmentDb,
    playing: true,
    measuring: state.kind === "measuring" ? state : null,
    remeasuresNextTime: false,
  };
}

/** Um jogo da biblioteca, fechado. */
export function closedGame(game: LibraryGame): LibraryEntry {
  return { ...game, gainDb: game.gainDb ?? 0, playing: false, measuring: null, remeasuresNextTime: false };
}

/**
 * A biblioteca com o que acontece agora: enquanto um jogo está aberto, vale o que a sessão dele diz. Os fechados
 * continuam os mesmos objetos, e as linhas deles não se refazem enquanto o som de um jogo desliza.
 */
export function withSessions(closed: LibraryEntry[], sessions: SessionView[]): LibraryEntry[] {
  const open = new Map(sessions.map((session) => [session.game, session]));
  return closed.map((game) => {
    const session = open.get(game.game);
    if (!session) return game;
    const { isGame, ignored, lastSeenMs } = game;
    const remeasuresNextTime = game.loudnessLufs === null && session.loudnessLufs !== null;
    return { ...openGame(session), isGame, ignored, lastSeenMs, remeasuresNextTime };
  });
}

/** O mesmo jogo com outro ajuste: o volume em que ele vai tocar, pela conta do motor. */
export function withAdjustment<G extends Game>(game: G, adjustmentDb: number, referenceLufs: number): G {
  if (game.ignored || game.loudnessLufs === null) return game;
  return { ...game, adjustmentDb, gainDb: gainFor(game.loudnessLufs, adjustmentDb, referenceLufs) };
}
