// Uma biblioteca de exemplo, para ver a interface no navegador com `npm run ui:dev`. Nada daqui vai no app.
// Os jogos são de verdade, e os volumes são só um exemplo. As capas vêm da Steam deste PC
// (`scripts/steam-art.mjs`).
//
// `?cena=` escolhe a situação: `tocando` (a padrão), `medindo`, `mudo` (medindo um jogo em silêncio),
// `parado`, `cheia` (300 jogos), `novo` (a primeira vez que o Stapes abre), `sem-steam`, `esperando` (o motor
// não responde) ou `outra-versao` (ele é de outra versão do Stapes).

import type { EngineHandlers, EngineLink } from "../lib/engine";
import { DEFAULT_REFERENCE, toLufs } from "../lib/levels";
import { SampleEngine, type SampleGame } from "../lib/sample";

const HOUR_MS = 60 * 60 * 1000;
const DAY_MS = 24 * HOUR_MS;

const game = (appId: number, title: string, known: Partial<SampleGame> = {}): SampleGame => {
  const image = (kind: string) => `/steam/${appId}/${kind}.jpg`;
  return {
    game: `steam:${appId}`,
    title,
    art: { cover: image("cover"), banner: image("banner"), hero: image("hero") },
    ...known,
  };
};

const LOUD = game(359550, "Rainbow Six Siege", { loudnessLufs: -17.5, lastSeen: 2 * HOUR_MS });
const NEW = game(2001120, "Split Fiction", { lastSeen: 5 * DAY_MS });
const GAMES: SampleGame[] = [
  LOUD,
  NEW,
  game(304390, "FOR HONOR", { loudnessLufs: -12, lastSeen: 26 * HOUR_MS }),
  game(21690, "Resident Evil 5", { loudnessLufs: -27, adjustmentDb: -3.1, lastSeen: 3 * DAY_MS }),
  game(435150, "Divinity: Original Sin 2", { loudnessLufs: -24.5, lastSeen: 6 * DAY_MS }),
  game(1225570, "Unravel Two", { loudnessLufs: -32, lastSeen: 7 * DAY_MS }),
  game(1091500, "Cyberpunk 2077"),
  game(1426210, "It Takes Two"),
  game(582010, "Monster Hunter: World"),
  game(3527290, "PEAK"),
  game(620, "Portal 2"),
  game(739630, "Phasmophobia", { ignored: true, lastSeen: 2 * DAY_MS }),
  game(431960, "Wallpaper Engine", { isGame: false, lastSeen: 4 * DAY_MS }),
];

/** Como a biblioteca é na primeira vez: nada foi medido, nem aberto com o Stapes. */
const UNTOUCHED = GAMES.map(({ game, title, art }) => ({ game, title, art }));

/** Os mesmos jogos muitas vezes: a biblioteca de quem compra em toda promoção. */
const MANY = Array.from({ length: 300 }, (_, index): SampleGame => {
  const copied = GAMES[index % GAMES.length]!;
  const turn = Math.floor(index / GAMES.length);
  return turn === 0 ? copied : { ...copied, game: `${copied.game}-${turn}`, title: `${copied.title} ${turn + 1}` };
});

/** Um motor que só diz isto, e nada mais. */
const saying = (first: (handlers: EngineHandlers) => void): EngineLink => ({
  connect(handlers) {
    first(handlers);
    return () => {};
  },
  send() {},
  watch() {},
});

/** O motor da cena pedida no endereço. */
export function openScene(): EngineLink {
  const library = { games: GAMES, referenceLufs: toLufs(47) };
  switch (new URLSearchParams(location.search).get("cena")) {
    case "medindo":
      return new SampleEngine({ ...library, playing: NEW.game });
    case "mudo":
      return new SampleEngine({ ...library, playing: NEW.game, silent: true });
    case "parado":
      return new SampleEngine(library);
    case "cheia":
      return new SampleEngine({ ...library, games: MANY, playing: LOUD.game });
    case "novo":
      return new SampleEngine({
        games: UNTOUCHED,
        referenceLufs: DEFAULT_REFERENCE,
        settings: { referenceChosen: false },
      });
    case "sem-steam":
      return new SampleEngine({ ...library, games: [] });
    case "esperando":
      return saying(() => {});
    case "outra-versao":
      return saying(({ hello }) => hello?.("2.0.0", false));
    default:
      return new SampleEngine({ ...library, playing: LOUD.game });
  }
}
