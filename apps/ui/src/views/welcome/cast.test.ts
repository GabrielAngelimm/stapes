import { describe, expect, it } from "vitest";

import { LOUD_GAME_LUFS, toLufs } from "../../lib/levels";
import type { LibraryGame } from "../../lib/protocol";
import { pickCast } from "./cast";

const REFERENCE = toLufs(47);

const game = (title: string, known: Partial<LibraryGame> = {}): LibraryGame => ({
  game: `exe:${title}.exe`,
  title,
  isGame: true,
  ignored: false,
  loudnessLufs: null,
  gainDb: null,
  adjustmentDb: 0,
  source: { kind: "unknown" },
  lastSeenMs: null,
  art: { cover: null, banner: null, hero: `${title}.jpg` },
  ...known,
});

describe("o elenco da apresentação", () => {
  it("na primeira vez, os maiores jogos da biblioteca servem de exemplo", () => {
    const cast = pickCast([game("maior"), game("segundo"), game("terceiro")], REFERENCE);
    expect(cast.loud?.title).toBe("maior");
    expect(cast).toMatchObject({ loudnessLufs: LOUD_GAME_LUFS, isExample: true });
    expect(cast.unknown?.title).toBe("segundo");
  });

  it("um jogo já medido e alto demais conta a própria história", () => {
    const cast = pickCast([game("novo"), game("baixo", { loudnessLufs: -32 }), game("alto", { loudnessLufs: -14 })], REFERENCE);
    expect(cast.loud?.title).toBe("alto");
    expect(cast).toMatchObject({ loudnessLufs: -14, isExample: false });
    expect(cast.unknown?.title).toBe("novo");
  });

  it("um jogo que o jogador ajustou, ou que mal passa da linha, não serve de prova", () => {
    const games = [
      game("ajustado", { loudnessLufs: -14, adjustmentDb: 3 }),
      game("quase", { loudnessLufs: toLufs(50) }),
      game("novo"),
    ];
    expect(pickCast(games, REFERENCE)).toMatchObject({ loud: { title: "novo" }, isExample: true });
  });

  it("só entra quem é jogo, está protegido e tem arte", () => {
    const games = [
      game("programa", { isGame: false }),
      game("desligado", { ignored: true }),
      game("sem arte", { art: { cover: "capa.jpg", banner: null, hero: null } }),
      game("jogo"),
    ];
    expect(pickCast(games, REFERENCE)).toMatchObject({ loud: { title: "jogo" }, unknown: null });
    expect(pickCast([], REFERENCE)).toMatchObject({ loud: null, unknown: null });
  });
});
