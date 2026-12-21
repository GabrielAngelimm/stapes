// Um motor de mentira, com as regras de volume do de verdade. Na apresentação, ele toca um jogo para o
// jogador experimentar o painel. No navegador, durante o desenvolvimento, é o motor inteiro (`dev/`).

import type { EngineHandlers, EngineLink, WatchSubject } from "./engine";
import { ADJUSTMENT, clampTo, gainFor } from "./levels";
import type {
  GameArt,
  GameKey,
  Library,
  LibraryGame,
  MeterFrame,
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

/** Quanto um jogo novo abre mais baixo, até o jogador escolher outra proteção. */
const DEFAULT_BLIND_SHIELD = -12;
const NEEDED_SECONDS = 20;
/** De quanto em quanto tempo o motor manda um quadro do medidor. */
const FRAME_MS = 66;
/** Quanto a biblioteca leva para chegar. */
const LIBRARY_MS = 120;
/** Quanto depois de a página abrir o jogo tocando dá o aviso dele. */
const NOTICE_MS = 300;
/** O volume que um jogo ainda não medido tem. */
const UNMEASURED_LUFS = -14;

/** Um quadro do medidor que oscila como um jogo de verdade. */
const meterFrame = (session: SessionView, t: number): MeterFrame => {
  const around = session.loudnessLufs ?? UNMEASURED_LUFS;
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
  #handlers: EngineHandlers = {};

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
    handlers.hello?.("1.0.0", true);
    handlers.snapshot?.(this.#snapshot());
    const notice = setTimeout(() => {
      const session = this.#session();
      if (session) handlers.gameOpened?.(session);
    }, NOTICE_MS);
    const meter = setInterval(() => {
      const session = this.#session();
      if (session && !this.#silent) handlers.meter?.(meterFrame(session, performance.now()));
    }, FRAME_MS);
    const measuring = setInterval(() => this.#hearOneSecond(), 1000);
    return () => {
      clearTimeout(notice);
      clearInterval(meter);
      clearInterval(measuring);
      this.#handlers = {};
    };
  }

  watch(subject: WatchSubject, enabled: boolean): void {
    if (subject === "library" && enabled) setTimeout(() => this.#handlers.library?.(this.#library()), LIBRARY_MS);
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
        this.#heardSeconds = 0;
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
    this.#tell();
  }

  #tell(): void {
    this.#handlers.snapshot?.(this.#snapshot());
    this.#handlers.library?.(this.#library());
  }

  /** A medição anda um segundo. No último, o volume do jogo passa a ser conhecido. */
  #hearOneSecond(): void {
    const session = this.#session();
    if (this.#silent || session?.state.kind !== "measuring") return;
    this.#heardSeconds += 1;
    if (this.#heardSeconds >= NEEDED_SECONDS) {
      this.#change(session.game, (game) => (game.loudnessLufs = UNMEASURED_LUFS));
    }
    this.#tell();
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
        lastSeenMs: this.#lastSeenMs(game),
        art: game.art,
      }),
    );
    return { games };
  }
}
