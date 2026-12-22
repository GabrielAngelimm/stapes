// A biblioteca da janela principal: ordem, filtros, busca e o estado escrito de cada jogo.
// Sem nada de tela aqui, para que as regras sejam testáveis.

import { NOT_A_GAME, OPENS_LOW, UNMEASURED, UNPROTECTED, describeLouder, describeVolume } from "./format";
import type { LibraryEntry } from "./game";
import { automaticLevel, isMeasured, loweredBy, standingOf, type Measured } from "./levels";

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

export function matchesFilter(game: LibraryEntry, filter: LibraryFilter): boolean {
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

export function countByFilter(games: LibraryEntry[]): Record<LibraryFilter, number> {
  const counts: Record<LibraryFilter, number> = { all: 0, measured: 0, never: 0, ignored: 0, notGames: 0 };
  for (const game of games) {
    for (const { id } of FILTERS) if (matchesFilter(game, id)) counts[id] += 1;
  }
  return counts;
}

/** Só as letras e os números, sem acentos nem caixa: "pokemon" acha "Pokémon™", e "its" acha "It’s". */
function fold(text: string): string {
  return text.normalize("NFD").replace(/[^\p{L}\p{N}]/gu, "").toLowerCase();
}

export function matchesSearch(game: { title: string }, query: string): boolean {
  return fold(game.title).includes(fold(query));
}

/** O jogo tocando primeiro, depois os já abertos (o mais recente antes) e os nunca abertos, por nome. */
export function sortLibrary(games: LibraryEntry[]): LibraryEntry[] {
  const rank = (game: LibraryEntry) => (game.playing ? 0 : game.lastSeenMs !== null ? 1 : 2);
  const collator = new Intl.Collator("pt-BR", { sensitivity: "base" });
  return games.toSorted(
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
export function describeState(game: LibraryEntry, referenceLufs: number): WrittenState {
  if (!game.isGame) return { sign: "notAGame", text: NOT_A_GAME, about: "O Stapes não mexe no som dele" };
  if (game.ignored) return { sign: "unprotected", text: UNPROTECTED, about: "Toca no volume original" };
  if (game.measuring) return { sign: "unmeasured", text: "Medindo agora", about: OPENS_LOW };
  if (isMeasured(game)) {
    const state = describeMeasured(game, referenceLufs);
    return game.playing ? { ...state, text: "Protegendo agora", about: state.text } : state;
  }
  return game.lastSeenMs === null
    ? { sign: "unmeasured", text: "Nunca aberto", about: "Na primeira vez, abre mais baixo" }
    : { sign: "unmeasured", text: UNMEASURED, about: "Abre mais baixo até ser medido" };
}

function describeMeasured(game: Measured<LibraryEntry>, referenceLufs: number): WrittenState {
  const text = describeVolume(game, referenceLufs);
  switch (standingOf(game, referenceLufs)) {
    case "adjusted": {
      const automatic = automaticLevel(game.loudnessLufs, referenceLufs);
      return { sign: "adjusted", text, about: `Sem o ajuste, tocaria em ${automatic}` };
    }
    case "lowered":
      return { sign: "lowered", text, about: `Era ${describeLouder(loweredBy(game, referenceLufs))}` };
    default:
      return { sign: "fine", text, about: "Não precisa baixar" };
  }
}
