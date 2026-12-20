// A biblioteca da janela principal: ordem, filtros, busca e o estado escrito de cada jogo.
// Sem nada de tela aqui, para que as regras sejam testáveis.

import { NOT_A_GAME, UNPROTECTED, describeLouder, describeSession, describeVolume, formatAutomatic } from "./format";
import { gameVolume, isAdjusted } from "./levels";
import type { GameKey, LibraryGame, SessionView } from "./protocol";

/**
 * "Ignorado" no motor é um jogo em que o jogador desligou a proteção. `notGames` são os programas que
 * ele tirou da biblioteca: não contam em nenhum outro filtro.
 */
export type LibraryFilter = "all" | "measured" | "never" | "ignored" | "notGames";

export const FILTERS: { id: LibraryFilter; label: string }[] = [
  { id: "all", label: "Todos" },
  { id: "measured", label: "Medidos" },
  { id: "never", label: "Nunca abertos" },
  { id: "ignored", label: "Sem proteção" },
  { id: "notGames", label: "Não são jogos" },
];

export function isMeasured(game: LibraryGame): boolean {
  return game.loudnessLufs !== null;
}

export function matchesFilter(game: LibraryGame, filter: LibraryFilter): boolean {
  if (!game.isGame) return filter === "notGames";
  switch (filter) {
    case "all":
      return true;
    case "measured":
      return isMeasured(game);
    case "never":
      return game.lastSeenMs === null && !game.ignored;
    case "ignored":
      return game.ignored;
    case "notGames":
      return false;
  }
}

export function countByFilter(games: LibraryGame[]): Record<LibraryFilter, number> {
  const counts: Record<LibraryFilter, number> = { all: 0, measured: 0, never: 0, ignored: 0, notGames: 0 };
  for (const game of games) {
    for (const { id } of FILTERS) if (matchesFilter(game, id)) counts[id] += 1;
  }
  return counts;
}

/** Sem acentos e sem caixa: "pokemon" acha "Pokémon". */
function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

export function matchesSearch(game: LibraryGame, query: string): boolean {
  const wanted = fold(query.trim());
  return wanted === "" || fold(game.title).includes(wanted);
}

/** O jogo tocando primeiro, depois os já abertos (o mais recente antes) e os nunca abertos, por nome. */
export function sortLibrary(games: LibraryGame[], playing: ReadonlySet<GameKey>): LibraryGame[] {
  const rank = (game: LibraryGame) => (playing.has(game.game) ? 0 : game.lastSeenMs !== null ? 1 : 2);
  const collator = new Intl.Collator("pt-BR", { sensitivity: "base" });
  return [...games].sort(
    (a, b) =>
      rank(a) - rank(b) ||
      (b.lastSeenMs ?? 0) - (a.lastSeenMs ?? 0) ||
      collator.compare(a.title, b.title),
  );
}

/** O desenho que resume o estado de um jogo. */
export type StateSign = "lowered" | "fine" | "adjusted" | "unmeasured" | "unprotected" | "notAGame";

/** O estado de um jogo na lista: o que acontece com ele e, embaixo, o que isso muda no som. */
export interface WrittenState {
  sign: StateSign;
  text: string;
  about: string;
}

/** O que a coluna "Estado" diz de um jogo. */
export function describeLibraryState(
  game: LibraryGame,
  session: SessionView | undefined,
  referenceLufs: number,
): WrittenState {
  const resting = describeResting(game, referenceLufs);
  switch (session?.state.kind) {
    case "measuring":
      return { sign: "unmeasured", text: "Medindo agora", about: describeSession(session, referenceLufs) };
    case "protecting":
    case "adjusting":
      return { ...resting, text: "Protegendo agora", about: resting.text };
    case "paused":
      return { sign: "unprotected", text: "Pausado", about: "Toca no volume original" };
    default:
      return resting;
  }
}

/** Um jogo fechado, ou aberto sem o Stapes agir sobre ele. */
function describeResting(game: LibraryGame, referenceLufs: number): WrittenState {
  const { loudnessLufs, gainDb, adjustmentDb } = game;
  if (!game.isGame) return { sign: "notAGame", text: NOT_A_GAME, about: "O Stapes não mexe no som dele" };
  if (game.ignored) return { sign: "unprotected", text: UNPROTECTED, about: "Toca no volume original" };
  if (loudnessLufs === null) {
    return game.lastSeenMs === null
      ? { sign: "unmeasured", text: "Nunca aberto", about: "Na primeira vez, abre mais baixo" }
      : { sign: "unmeasured", text: "Ainda sem medição", about: "Abre mais baixo até ser medido" };
  }
  const text = describeVolume({ loudnessLufs, gainDb, adjustmentDb }, referenceLufs);
  if (isAdjusted(game, referenceLufs)) {
    return { sign: "adjusted", text, about: `Sem o ajuste, tocaria em ${formatAutomatic(loudnessLufs, referenceLufs)}` };
  }
  return gameVolume(game)?.lowered
    ? { sign: "lowered", text, about: `Era ${describeLouder(-(gainDb ?? 0))}` }
    : { sign: "fine", text, about: "Não precisa baixar" };
}
