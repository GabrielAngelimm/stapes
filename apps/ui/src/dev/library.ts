// Uma biblioteca de exemplo, para ver a interface no navegador com `npm run ui:dev`. Nada daqui vai no app,
// e os jogos são inventados.
//
// `?cena=` escolhe a situação: `tocando` (a padrão), `medindo`, `mudo` (medindo um jogo em silêncio),
// `parado`, `novo` (a primeira vez que o Stapes abre) ou `sem-steam`.

import { DEFAULT_REFERENCE, toLufs } from "../lib/levels";
import { SampleEngine, type SampleGame } from "../lib/sample";

const HOUR_MS = 60 * 60 * 1000;
const DAY_MS = 24 * HOUR_MS;

const ART = import.meta.glob<string>("./art/*.jpg", { eager: true, query: "?url", import: "default" });

const game = (slug: string, title: string, known: Partial<SampleGame> = {}): SampleGame => {
  const image = (kind: string) => ART[`./art/${slug}-${kind}.jpg`] ?? null;
  return { game: `exe:${slug}.exe`, title, art: { cover: image("capa"), banner: image("banner") }, ...known };
};

const LOUD = game("ultima-orbita", "Última Órbita", { loudnessLufs: -17.5, lastSeen: 2 * HOUR_MS });
const NEW = game("coroa-de-brasa", "Coroa de Brasa", { lastSeen: 5 * DAY_MS });
const GAMES: SampleGame[] = [
  LOUD,
  game("linha-vermelha", "Linha Vermelha", { loudnessLufs: -12, lastSeen: 26 * HOUR_MS }),
  game("mare-alta", "Maré Alta", { loudnessLufs: -27, adjustmentDb: -3.1, lastSeen: 3 * DAY_MS }),
  NEW,
  game("vale-das-lanternas", "Vale das Lanternas", { loudnessLufs: -24.5, lastSeen: 6 * DAY_MS }),
  game("a-raposa-e-a-lua", "A Raposa e a Lua", { loudnessLufs: -32, lastSeen: 7 * DAY_MS }),
  game("bola-de-pano", "Bola de Pano"),
  game("chuva-de-neon", "Chuva de Néon"),
  game("fenda-norte", "Fenda Norte"),
  game("ilha-mecanica", "Ilha Mecânica"),
  game("mil-torres", "Mil Torres"),
  game("sinal-fantasma", "Sinal Fantasma", { ignored: true, lastSeen: 2 * DAY_MS }),
  game("papel-de-parede", "Papel de Parede Vivo", { isGame: false, lastSeen: 4 * DAY_MS }),
];

/** O motor da cena pedida no endereço. */
export function openScene(): SampleEngine {
  const library = { games: GAMES, referenceLufs: toLufs(47) };
  switch (new URLSearchParams(location.search).get("cena")) {
    case "medindo":
      return new SampleEngine({ ...library, playing: NEW.game });
    case "mudo":
      return new SampleEngine({ ...library, playing: NEW.game, silent: true });
    case "parado":
      return new SampleEngine(library);
    case "novo":
      return new SampleEngine({ games: GAMES, referenceLufs: DEFAULT_REFERENCE, settings: { referenceChosen: false } });
    case "sem-steam":
      return new SampleEngine({ ...library, games: [] });
    default:
      return new SampleEngine({ ...library, playing: LOUD.game });
  }
}
