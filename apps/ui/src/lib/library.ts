// A biblioteca da janela principal: ordem, filtros, busca e o estado escrito de cada jogo.
// Sem nada de tela aqui, para que as regras sejam testáveis.

import { NOT_A_GAME, UNPROTECTED, describeState, describeVolume } from "./format";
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

export interface WrittenState {
  text: string;
  tone: "on" | "wait" | "idle";
  /** As três barras só aparecem quando o Stapes está agindo sobre o jogo agora. */
  bars: boolean;
}

/** O que a coluna "Estado" diz de um jogo. */
export function describeLibraryState(
  game: LibraryGame,
  session: SessionView | undefined,
  referenceLufs: number,
): WrittenState {
  if (session && session.state.kind !== "ignored") return { ...describeState(session.state), bars: true };
  return { text: describeResting(game, referenceLufs), tone: "idle", bars: false };
}

/** Um jogo em que o Stapes não está agindo agora. */
function describeResting(game: LibraryGame, referenceLufs: number): string {
  const { loudnessLufs } = game;
  if (!game.isGame) return NOT_A_GAME;
  if (game.ignored) return UNPROTECTED;
  if (loudnessLufs !== null) return describeVolume({ ...game, loudnessLufs }, referenceLufs);
  return game.lastSeenMs === null ? "Nunca aberto" : "Ainda sem medição";
}
