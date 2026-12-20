// Um motor de mentira, com as regras de volume do de verdade. Na apresentação, ele toca um jogo para o
// jogador experimentar o painel. No navegador, durante o desenvolvimento, é o motor inteiro (`dev/`).

import type { EngineHandlers, EngineLink, WatchSubject } from "./engine";
import { ADJUSTMENT, DEFAULT_BLIND_SHIELD, clampTo, gainFor } from "./levels";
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

/** Um jogo de exemplo: só o que o motor de verdade teria medido ou ouvido do jogador. */
export interface SampleGame {
  game: GameKey;
  title: string;
  art: GameArt;
  loudnessLufs?: number;
  /** Quantas pessoas o mediram, se o volume veio da comunidade. */
  measurements?: number;
  adjustmentDb?: number;
  /** Há quantos milissegundos foi aberto. */
  lastSeen?: number;
  ignored?: boolean;
  isGame?: boolean;
}

export interface Sample {
  games: SampleGame[];
  referenceLufs: number;
  /** O jogo aberto agora. */
  playing?: GameKey;
  /** O jogo aberto está mudo: nada chega ao medidor, e a medição não anda. */
  silent?: boolean;
  settings?: Partial<Settings>;
}

const NEEDED_SECONDS = 20;
/** De quanto em quanto tempo o motor manda um quadro do medidor. */
const FRAME_MS = 66;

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
  readonly #started = Date.now();
  readonly #playing: GameKey | undefined;
  readonly #silent: boolean;
  #games: SampleGame[];
  #referenceLufs: number;
  #settings: Settings;
  #heardSeconds = 14;
  #handlers: EngineHandlers | null = null;

  constructor({ games, referenceLufs, playing, silent = false, settings }: Sample) {
    this.#games = structuredClone(games);
    this.#referenceLufs = referenceLufs;
    this.#playing = playing;
    this.#silent = silent;
    this.#settings = {
      referenceChosen: true,
      blindShieldDb: DEFAULT_BLIND_SHIELD,
      launchNotice: true,
      startWithWindows: true,
      ...settings,
    };
  }

  connect(handlers: EngineHandlers): () => void {
    this.#handlers = handlers;
    handlers.hello?.("1.0.0");
    handlers.snapshot(this.#snapshot());
    const meter = setInterval(() => {
      const session = this.#session();
      if (session && !this.#silent) handlers.meter?.(meterFrame(session, performance.now()));
    }, FRAME_MS);
    const measuring = setInterval(() => {
      if (this.#silent || this.#session()?.state.kind !== "measuring") return;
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
    const game = this.#games.find((candidate) => candidate.game === wanted);
    if (game) change(game);
  }

  #gain(game: SampleGame): number | null {
    if (game.loudnessLufs === undefined) return null;
    return game.ignored ? 0 : gainFor(game.loudnessLufs, game.adjustmentDb ?? 0, this.#referenceLufs);
  }

  #session(): SessionView | null {
    const game = this.#games.find(({ game, isGame }) => game === this.#playing && isGame !== false);
    if (!game) return null;
    return {
      id: 1,
      game: game.game,
      title: game.title,
      state: this.#state(game),
      gainDb: this.#gain(game) ?? (game.ignored ? 0 : this.#settings.blindShieldDb),
      adjustmentDb: game.adjustmentDb ?? 0,
      loudnessLufs: game.loudnessLufs ?? null,
      source: source(game),
      art: game.art,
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
        .filter((game) => game.game !== session?.game)
        .slice(0, 3)
        .map((game) => ({
          game: game.game,
          title: game.title,
          loudnessLufs: game.loudnessLufs ?? null,
          gainDb: this.#gain(game),
          lastSeenMs: this.#lastSeenMs(game) ?? 0,
          art: game.art,
        })),
      steamGames: this.#games.length,
      settings: this.#settings,
    };
  }

  #library(): Library {
    const games = this.#games.map(
      (game): LibraryGame => ({
        game: game.game,
        title: game.title,
        isGame: game.isGame ?? true,
        ignored: game.ignored ?? false,
        loudnessLufs: game.loudnessLufs ?? null,
        gainDb: this.#gain(game),
        adjustmentDb: game.adjustmentDb ?? 0,
        source: source(game),
        lastSeenMs: this.#lastSeenMs(game),
        art: game.art,
      }),
    );
    return { games };
  }
}
