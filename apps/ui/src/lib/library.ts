// A biblioteca da janela principal: ordem, filtros, busca e o estado escrito de cada jogo.
// Sem nada de tela aqui, para que as regras sejam testáveis.

import { describeSource, describeState } from "./format";
import type { GameKey, LibraryGame, SessionView } from "./protocol";

export type LibraryFilter = "all" | "measured" | "never" | "ignored";

export const FILTERS: { id: LibraryFilter; label: string }[] = [
  { id: "all", label: "Todos" },
  { id: "measured", label: "Medidos" },
  { id: "never", label: "Nunca abertos" },
  { id: "ignored", label: "Ignorados" },
];

/** Abaixo disso, um ganho conta como "sem corte": é o que o mostrador arredonda para 0,0 dB. */
const NO_CUT_DB = -0.05;

export function isMeasured(game: LibraryGame): boolean {
  return game.loudnessLufs !== null;
}

export function matchesFilter(game: LibraryGame, filter: LibraryFilter): boolean {
  switch (filter) {
    case "all":
      return true;
    case "measured":
      return isMeasured(game);
    case "never":
      return game.lastSeenMs === null && !game.ignored;
    case "ignored":
      return game.ignored;
  }
}

export function countByFilter(games: LibraryGame[]): Record<LibraryFilter, number> {
  const counts: Record<LibraryFilter, number> = { all: 0, measured: 0, never: 0, ignored: 0 };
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

/**
 * O jogo tocando primeiro, depois os já abertos (o mais recente antes), os nunca abertos em
 * ordem alfabética e, no fim, os ignorados.
 */
export function sortLibrary(games: LibraryGame[], playing: ReadonlySet<GameKey>): LibraryGame[] {
  const rank = (game: LibraryGame) =>
    playing.has(game.game) ? 0 : game.ignored ? 3 : game.lastSeenMs !== null ? 1 : 2;
  const collator = new Intl.Collator("pt-BR", { sensitivity: "base" });
  return [...games].sort(
    (a, b) =>
      rank(a) - rank(b) ||
      (b.lastSeenMs ?? 0) - (a.lastSeenMs ?? 0) ||
      collator.compare(a.title, b.title),
  );
}

/** O Stapes não corta nada deste jogo (e nunca aumenta), sem ajuste fino do jogador. */
function isUncut(game: LibraryGame): boolean {
  return game.loudnessLufs !== null && (game.gainDb ?? 0) > NO_CUT_DB && Math.round(game.adjustmentDb * 10) === 0;
}

/** O jogo já toca abaixo da referência: o Stapes não corta nada. */
export function isBelowReference(game: LibraryGame, referenceLufs: number): boolean {
  return isUncut(game) && (game.loudnessLufs ?? 0) <= referenceLufs;
}

/** No modo "Contra susto", um jogo um pouco acima da referência fica como o jogador deixou. */
export function isNearReference(game: LibraryGame, referenceLufs: number): boolean {
  return isUncut(game) && (game.loudnessLufs ?? 0) > referenceLufs;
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
  if (session) return { ...describeState(session.state), bars: true };
  if (game.ignored) return { text: "Ignorado", tone: "idle", bars: false };
  if (isBelowReference(game, referenceLufs)) return { text: "Abaixo da referência", tone: "idle", bars: false };
  if (isNearReference(game, referenceLufs)) return { text: "Perto da referência", tone: "idle", bars: false };
  if (isMeasured(game)) return { text: describeSource(game.source, true), tone: "idle", bars: false };
  if (game.lastSeenMs !== null) return { text: "Ainda sem medição", tone: "idle", bars: false };
  return { text: "Nunca aberto", tone: "idle", bars: false };
}
