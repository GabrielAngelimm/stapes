// O elenco da apresentação: jogos do próprio jogador, com a arte que a Steam já guardou neste PC. Ele
// reconhece cada um, e o app não precisa levar a imagem de nenhum.

import { LOUD_GAME_LUFS, measuredGames, toLevel } from "../../lib/levels";
import type { LibraryGame } from "../../lib/protocol";

/** Sem jogo nenhum para mostrar, a tela diz o que abriria ali, em vez de inventar um. */
export const ANY_GAME: Pick<LibraryGame, "game" | "title" | "art"> = {
  game: "exe:jogo.exe",
  title: "Seu jogo",
  art: { cover: null, banner: null, hero: null },
};

export interface Cast {
  /** Um jogo alto demais. */
  loud: LibraryGame | null;
  /** O volume que ele tem sozinho. */
  loudnessLufs: number;
  /** Esse volume é só um exemplo, e não o que o Stapes mediu. */
  isExample: boolean;
  /** Um jogo que o Stapes ainda não conhece. */
  unknown: LibraryGame | null;
}

/** Quanto um jogo medido precisa passar do volume do jogador para mostrar o que o Stapes faz. */
const CLEARLY_LOUDER = 10;

/**
 * Escolhe quem aparece. Se algum jogo já medido é alto demais, a história é a dele, com o número de verdade.
 * Se não, o primeiro da biblioteca serve de exemplo: o motor manda os maiores antes, e esses o jogador conhece.
 */
export function pickCast(games: LibraryGame[], referenceLufs: number): Cast {
  const shown = games.filter((game) => game.isGame && !game.ignored && game.art.hero !== null);
  const measured = measuredGames(shown).find(
    ({ adjustmentDb, loudnessLufs }) =>
      adjustmentDb === 0 && toLevel(loudnessLufs) - toLevel(referenceLufs) >= CLEARLY_LOUDER,
  );
  const unmeasured = shown.filter((game) => game.loudnessLufs === null);
  const loud = measured ?? unmeasured[0] ?? shown[0] ?? null;
  const others = [...unmeasured, ...shown].filter((game) => game !== loud);
  return {
    loud,
    loudnessLufs: measured?.loudnessLufs ?? LOUD_GAME_LUFS,
    isExample: measured === undefined,
    unknown: others[0] ?? null,
  };
}
