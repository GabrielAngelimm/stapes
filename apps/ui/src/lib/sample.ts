// Um motor de mentira, para desenvolver a interface no navegador. O app de verdade nunca
// carrega este arquivo: lá, tudo vem do motor pelo IPC.
//
// `?cena=` escolhe a situação: `tocando` (a padrão), `medindo`, `mudo` (medindo um jogo
// em silêncio), `parado`, `novo` (o jogador ainda não escolheu o volume dele) ou `sem-steam`.

import type { EngineHandlers, EngineLink, WatchSubject } from "./engine";
import { ADJUSTMENT, DEFAULT_REFERENCE, clampTo, gainFor, toLufs } from "./levels";
import type {
  GameArt,
  GameKey,
  Library,
  LibraryGame,
  MeterFrame,
  ProfileSource,
  SessionState,
  SessionView,
  Settings,
  Snapshot,
  ToEngine,
} from "./protocol";

type Scene = "tocando" | "medindo" | "mudo" | "parado" | "novo" | "sem-steam";

const HOUR_MS = 60 * 60 * 1000;
const DAY_MS = 24 * HOUR_MS;
const NEEDED_SECONDS = 20;

const DEFAULT_SETTINGS: Settings = {
  referenceChosen: true,
  blindShieldDb: -12,
  launchNotice: true,
  startWithWindows: true,
};

/** Um jogo de exemplo: só o que o motor de verdade teria medido ou ouvido do jogador. */
interface SampleGame {
  appId: number;
  title: string;
  loudnessLufs?: number;
  measurements?: number;
  adjustmentDb?: number;
  lastSeen?: number;
  ignored?: boolean;
  isGame?: boolean;
}

const GAMES: SampleGame[] = [
  { appId: 359550, title: "Tom Clancy's Rainbow Six Siege", loudnessLufs: -17.5, lastSeen: 2 * HOUR_MS },
  { appId: 1091500, title: "Cyberpunk 2077", loudnessLufs: -12, lastSeen: 26 * HOUR_MS },
  { appId: 304390, title: "FOR HONOR", loudnessLufs: -27, adjustmentDb: -3.1, lastSeen: 3 * DAY_MS },
  { appId: 21690, title: "Resident Evil 5", lastSeen: 5 * DAY_MS },
  { appId: 815370, title: "Green Hell", loudnessLufs: -24.5, measurements: 312, lastSeen: 6 * DAY_MS },
  { appId: 1225570, title: "Unravel Two", loudnessLufs: -32, lastSeen: 7 * DAY_MS },
  { appId: 730, title: "Counter-Strike 2" },
  { appId: 1245620, title: "ELDEN RING" },
  { appId: 553850, title: "HELLDIVERS™ 2" },
  { appId: 435150, title: "Divinity: Original Sin 2" },
  { appId: 1326470, title: "Sons Of The Forest" },
  { appId: 1812620, title: "DSX", ignored: true, lastSeen: 2 * DAY_MS },
  { appId: 431960, title: "Wallpaper Engine", isGame: false, lastSeen: 4 * DAY_MS },
];

const key = (game: SampleGame): GameKey => `steam:${game.appId}`;

/** No navegador não há cache da Steam: a arte vem da loja. */
const art = (game: SampleGame): GameArt => {
  const folder = `https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/${game.appId}`;
  return { cover: `${folder}/library_600x900.jpg`, banner: `${folder}/header.jpg` };
};

const source = (game: SampleGame): ProfileSource => {
  if (game.adjustmentDb) return { kind: "adjusted" };
  if (game.loudnessLufs === undefined) return { kind: "unknown" };
  return game.measurements ? { kind: "community", measurements: game.measurements } : { kind: "measured" };
};

/** Um quadro do medidor que oscila como um jogo de verdade. */
const meterFrame = (session: SessionView, t: number): MeterFrame => {
  const around = session.loudnessLufs ?? -14;
  const inputLufs = around + 1.6 * Math.sin(t / 310) + 0.9 * Math.sin(t / 97);
  return { session: session.id, inputLufs, outputLufs: inputLufs + session.gainDb };
};

export class SampleEngine implements EngineLink {
  readonly #scene = (new URLSearchParams(location.search).get("cena") ?? "tocando") as Scene;
  readonly #started = Date.now();
  #games = this.#scene === "sem-steam" ? [] : structuredClone(GAMES);
  #referenceLufs = this.#scene === "novo" ? DEFAULT_REFERENCE : toLufs(47);
  #settings = { ...DEFAULT_SETTINGS, referenceChosen: this.#scene !== "novo" };
  #heardSeconds = 14;
  #handlers: EngineHandlers | null = null;

  connect(handlers: EngineHandlers): () => void {
    this.#handlers = handlers;
    handlers.hello?.("0.1.0");
    handlers.snapshot(this.#snapshot());
    const meter = setInterval(() => {
      const session = this.#session();
      if (session && this.#scene !== "mudo") handlers.meter?.(meterFrame(session, performance.now()));
    }, 66);
    const measuring = setInterval(() => {
      if (this.#scene !== "medindo") return;
      this.#heardSeconds = (this.#heardSeconds + 1) % (NEEDED_SECONDS + 1);
      handlers.snapshot(this.#snapshot());
    }, 1000);
    return () => {
      clearInterval(meter);
      clearInterval(measuring);
      this.#handlers = null;
    };
  }

  watch(subject: WatchSubject, enabled: boolean): void {
    if (subject === "library" && enabled) setTimeout(() => this.#handlers?.library?.(this.#library()), 120);
  }

  send(message: ToEngine): void {
    switch (message.type) {
      case "setReference":
        this.#referenceLufs = message.lufs;
        this.#settings = { ...this.#settings, referenceChosen: true };
        break;
      case "setBlindShield":
        this.#settings = { ...this.#settings, blindShieldDb: message.db };
        break;
      case "setLaunchNotice":
        this.#settings = { ...this.#settings, launchNotice: message.enabled };
        break;
      case "setStartWithWindows":
        this.#settings = { ...this.#settings, startWithWindows: message.enabled };
        break;
      case "setAdjustment":
        this.#change(message.game, (game) => (game.adjustmentDb = clampTo(ADJUSTMENT, message.db)));
        break;
      case "remeasure":
        this.#change(message.game, (game) => delete game.loudnessLufs);
        break;
      case "ignore":
      case "protect":
        this.#change(message.game, (game) => (game.ignored = message.type === "ignore"));
        break;
      case "notAGame":
      case "isAGame":
        this.#change(message.game, (game) => (game.isGame = message.type === "isAGame"));
        break;
    }
    this.#handlers?.snapshot(this.#snapshot());
    this.#handlers?.library?.(this.#library());
  }

  onShowPanel(): () => void {
    return () => {};
  }

  /** Mostra o aviso do jogo tocando logo depois de abrir a página. */
  onGameOpened(callback: (session: SessionView) => void): () => void {
    const session = this.#session();
    const timer = setTimeout(() => session && callback(session), 300);
    return () => clearTimeout(timer);
  }

  #change(wanted: GameKey, change: (game: SampleGame) => void): void {
    const game = this.#games.find((candidate) => key(candidate) === wanted);
    if (game) change(game);
  }

  #gain(game: SampleGame): number | null {
    if (game.loudnessLufs === undefined) return null;
    return game.ignored ? 0 : gainFor(game.loudnessLufs, game.adjustmentDb ?? 0, this.#referenceLufs);
  }

  /** O jogo tocando nesta cena. */
  #playing(): SampleGame | undefined {
    const playing: Partial<Record<Scene, number>> = { tocando: 359550, medindo: 21690, mudo: 21690 };
    return this.#games.find((game) => game.appId === playing[this.#scene] && game.isGame !== false);
  }

  #session(): SessionView | null {
    const game = this.#playing();
    if (!game) return null;
    return {
      id: 1,
      game: key(game),
      title: game.title,
      state: this.#state(game),
      gainDb: this.#gain(game) ?? (game.ignored ? 0 : this.#settings.blindShieldDb),
      adjustmentDb: game.adjustmentDb ?? 0,
      loudnessLufs: game.loudnessLufs ?? null,
      source: source(game),
      art: art(game),
    };
  }

  #state(game: SampleGame): SessionState {
    if (game.ignored) return { kind: "ignored" };
    if (game.loudnessLufs !== undefined) return { kind: "protecting" };
    return { kind: "measuring", heardSeconds: this.#heardSeconds, neededSeconds: NEEDED_SECONDS };
  }

  #lastSeenMs(game: SampleGame): number | null {
    return game.lastSeen === undefined ? null : this.#started - game.lastSeen;
  }

  #snapshot(): Snapshot {
    const session = this.#session();
    return {
      referenceLufs: this.#referenceLufs,
      pausedUntilMs: null,
      sessions: session ? [session] : [],
      recent: this.#games
        .filter((game) => game.lastSeen !== undefined && game.isGame !== false && !game.ignored)
        .filter((game) => key(game) !== session?.game)
        .slice(0, 3)
        .map((game) => ({
          game: key(game),
          title: game.title,
          loudnessLufs: game.loudnessLufs ?? null,
          gainDb: this.#gain(game),
          lastSeenMs: this.#lastSeenMs(game) ?? 0,
          art: art(game),
        })),
      steamGames: this.#games.length,
      settings: this.#settings,
    };
  }

  #library(): Library {
    const games = this.#games.map(
      (game): LibraryGame => ({
        game: key(game),
        title: game.title,
        isGame: game.isGame ?? true,
        ignored: game.ignored ?? false,
        loudnessLufs: game.loudnessLufs ?? null,
        gainDb: this.#gain(game),
        adjustmentDb: game.adjustmentDb ?? 0,
        source: source(game),
        lastSeenMs: this.#lastSeenMs(game),
        art: art(game),
      }),
    );
    return { games };
  }
}
