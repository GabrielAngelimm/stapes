// As regras de volume que as telas compartilham (ADR 0012).
//
// O motor fala em LUFS e dB. O jogador vê um número só, de 0 a 100, em que o dobro do número soa
// como o dobro do volume. A conversão acontece aqui, e os limites espelham os de `stapes-core`
// (`policy.rs`): o motor também os aplica, então aqui servem só para os controles.

import type { LibraryGame, MeterFrame, SessionView } from "./protocol";

export interface Range {
  min: number;
  max: number;
  step: number;
}

// ----- A escala do jogador --------------------------------------------------------------------

export const LEVEL_MAX = 100;
/** O volume que vale 100: tão alto quanto os jogos mais altos. */
const LOUDEST_LUFS = -10;
/** Quantos dB a menos soam como metade do volume. */
const HALVING_DB = 10;

/** O número de um volume, sem arredondar: `−20 LUFS` é 50. */
export function toLevel(lufs: number): number {
  return Math.min(LEVEL_MAX, LEVEL_MAX * 2 ** ((lufs - LOUDEST_LUFS) / HALVING_DB));
}

/** O volume de um número: 50 é `−20 LUFS`. */
export function toLufs(level: number): number {
  return LOUDEST_LUFS + HALVING_DB * Math.log2(level / LEVEL_MAX);
}

/** "Seu volume": o mais alto que um jogo pode tocar. */
export const YOUR_VOLUME: Range = { min: 20, max: 90, step: 1 };

/** O que as telas mostram até o estado do motor chegar. */
export const DEFAULT_REFERENCE = -20;
export const DEFAULT_BLIND_SHIELD = -12;

// ----- O volume de um jogo --------------------------------------------------------------------

/** O volume de um jogo, nos números que o jogador vê. */
export interface GameVolume {
  /** O volume que o jogo tem sozinho. */
  original: number;
  /** O volume em que ele toca com o Stapes. */
  playing: number;
  /** O Stapes baixa este jogo? Uma diferença que some no arredondamento não conta. */
  lowered: boolean;
}

/** `null` enquanto o Stapes não mediu o jogo. */
export function gameVolume(game: { loudnessLufs: number | null; gainDb: number | null }): GameVolume | null {
  return game.loudnessLufs === null ? null : volumeAt(game.loudnessLufs, game.gainDb ?? 0);
}

function volumeAt(loudnessLufs: number, gainDb: number): GameVolume {
  const original = Math.round(toLevel(loudnessLufs));
  const playing = Math.round(toLevel(loudnessLufs + gainDb));
  return { original, playing, lowered: playing < original };
}

/** O ganho de um jogo com outro "Seu volume". A mesma conta do motor (`GainPolicy::gain_for`). */
export function gainFor(loudnessLufs: number, adjustmentDb: number, referenceLufs: number): number {
  return Math.min(0, Math.min(0, referenceLufs - loudnessLufs) + adjustmentDb);
}

/** Um jogo deste volume é mais alto que o do jogador, nos números que ele vê? */
export function isLouder(loudnessLufs: number, referenceLufs: number): boolean {
  return Math.round(toLevel(loudnessLufs)) > Math.round(toLevel(referenceLufs));
}

/** Os jogos que o Stapes já mediu, do mais alto ao mais baixo. */
export function measuredGames(games: LibraryGame[]): (LibraryGame & { loudnessLufs: number })[] {
  return games
    .filter((game): game is LibraryGame & { loudnessLufs: number } => game.isGame && game.loudnessLufs !== null)
    .sort((a, b) => b.loudnessLufs - a.loudnessLufs);
}

// ----- O ajuste de um jogo --------------------------------------------------------------------

/** Até onde o ajuste de um jogo vai, em dB. */
export const ADJUSTMENT = { min: -24, max: 24 } as const;
/** De quanto em quanto o volume de um jogo anda: um passo largo nas teclas, e o fino ao arrastar. */
export const GAME_STEP = { wide: 5, fine: 1 } as const;

export interface GameStop {
  level: number;
  /** O ajuste que leva o jogo a este número. */
  adjustmentDb: number;
}

/**
 * Os números em que o volume de um jogo pode parar, do mais baixo ao mais alto: os múltiplos do passo,
 * o volume que ele teria sem ajuste (sempre ajuste zero) e o original dele, de onde nunca passa.
 */
export function gameStops(loudnessLufs: number, referenceLufs: number, step: number): GameStop[] {
  const natural = loudnessLufs + gainFor(loudnessLufs, 0, referenceLufs);
  const round = (lufs: number) => Math.round(toLevel(lufs));
  const stops = new Map<number, number>();
  for (let level = step; level < round(loudnessLufs); level += step) {
    stops.set(level, toLufs(level) - natural);
  }
  stops.set(round(loudnessLufs), loudnessLufs - natural);
  stops.set(round(natural), 0);
  return [...stops]
    .map(([level, adjustmentDb]) => ({ level, adjustmentDb }))
    .filter(({ adjustmentDb }) => adjustmentDb >= ADJUSTMENT.min && adjustmentDb <= ADJUSTMENT.max)
    .sort((a, b) => a.level - b.level);
}

/** A parada antes ou depois de um ajuste, mesmo que ele esteja entre duas. */
export function neighborStop(stops: GameStop[], adjustmentDb: number, way: "lower" | "higher"): GameStop | undefined {
  const beyond = (stop: GameStop) => !isSameAdjustment(stop.adjustmentDb, adjustmentDb);
  return way === "lower"
    ? stops.findLast((stop) => beyond(stop) && stop.adjustmentDb < adjustmentDb)
    : stops.find((stop) => beyond(stop) && stop.adjustmentDb > adjustmentDb);
}

/** Por que o volume de um jogo não vai além: já é o original, ou o ajuste acabou. */
export type Limit = "original" | "highest" | "lowest";

/** O que segura o volume na última parada de um lado. */
export function limitOf(stops: GameStop[], loudnessLufs: number, way: "lower" | "higher"): Limit {
  if (way === "lower") return "lowest";
  return stops.at(-1)?.level === Math.round(toLevel(loudnessLufs)) ? "original" : "highest";
}

/** A parada mais próxima de um ponto da escala, para quem arrasta. */
export function nearestStop(stops: GameStop[], level: number): GameStop | undefined {
  const distance = (stop: GameStop) => Math.abs(stop.level - level);
  return stops.reduce<GameStop | undefined>(
    (best, stop) => (best && distance(best) <= distance(stop) ? best : stop),
    undefined,
  );
}

/** Dois ajustes são o mesmo, se a diferença some no arredondamento do motor? */
export function isSameAdjustment(one: number, other: number): boolean {
  return Math.abs(one - other) < 0.05;
}

/**
 * O ajuste do jogador muda o volume deste jogo, nos números que ele vê? Um ajuste guardado deixa de
 * mudar quando o "Seu volume" passa do ponto em que ele deixou o jogo.
 */
export function isAdjusted(
  { loudnessLufs, adjustmentDb }: { loudnessLufs: number | null; adjustmentDb: number },
  referenceLufs: number,
): boolean {
  if (loudnessLufs === null) return false;
  const playing = (db: number) => volumeAt(loudnessLufs, gainFor(loudnessLufs, db, referenceLufs)).playing;
  return playing(adjustmentDb) !== playing(0);
}

// ----- A primeira abertura --------------------------------------------------------------------

/** Quanto um jogo novo começa mais baixo, até ser medido. */
export const FIRST_OPENING = [
  { db: -6, strength: "light", label: "Leve", about: "Tira só o pior do susto" },
  { db: -12, strength: "medium", label: "Médio", about: "Sem susto e fácil de ouvir" },
  { db: -20, strength: "strong", label: "Forte", about: "Baixinho, para a noite" },
] as const;
export type Strength = (typeof FIRST_OPENING)[number]["strength"];

/** A opção mais próxima do que está guardado. */
export function firstOpening(blindShieldDb: number): (typeof FIRST_OPENING)[number] {
  const distance = (option: { db: number }) => Math.abs(option.db - blindShieldDb);
  return FIRST_OPENING.reduce((best, option) => (distance(option) < distance(best) ? option : best));
}

/** O jogo dos exemplos: alto demais, 87 na escala do jogador. */
export const LOUD_GAME_LUFS = -12;

/**
 * Um jogo alto demais na primeira vez que abre: o número dele, aquele em que esta proteção o abre, e
 * aquele em que ele fica depois de medido. `87`, `38` e `47`.
 */
export function firstOpeningExample(
  blindShieldDb: number,
  referenceLufs: number,
): { original: number; opening: number; measured: number } {
  const { original, playing: opening } = volumeAt(LOUD_GAME_LUFS, blindShieldDb);
  const { playing: measured } = volumeAt(LOUD_GAME_LUFS, gainFor(LOUD_GAME_LUFS, 0, referenceLufs));
  return { original, opening, measured };
}

// ----- O medidor ------------------------------------------------------------------------------

export const METER_SEGMENTS = 40;

/** Quantos segmentos do medidor um volume acende. */
export function meterSegments(lufs: number, segments = METER_SEGMENTS): number {
  return Math.round((toLevel(lufs) / LEVEL_MAX) * segments);
}

/** O que o medidor do jogo aberto mostra: o som de agora, ou o volume conhecido enquanto não chega. */
export function sessionLevels(
  session: SessionView,
  frame: MeterFrame | null,
): { inputLufs: number; outputLufs: number } {
  if (frame?.session === session.id) return { inputLufs: frame.inputLufs, outputLufs: frame.outputLufs };
  const inputLufs = session.loudnessLufs ?? -Infinity;
  return { inputLufs, outputLufs: inputLufs + session.gainDb };
}

/** O valor mais próximo dentro do intervalo. */
export function clampTo({ min, max }: { min: number; max: number }, value: number): number {
  return Math.min(max, Math.max(min, value));
}

