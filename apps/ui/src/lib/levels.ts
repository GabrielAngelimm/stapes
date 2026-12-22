// As regras de volume que as telas compartilham (ADR 0012).
//
// O motor fala em LUFS e dB. O jogador vê um número só, de 0 a 100, em que o dobro do número soa
// como o dobro do volume. A conversão acontece aqui, e os limites espelham os de `stapes-core`
// (`policy.rs`): o motor também os aplica, então aqui servem só para os controles.

import type { MeterFrame, SessionView } from "./protocol";

export interface Range {
  min: number;
  max: number;
}

/** O valor mais próximo dentro do intervalo. */
export function clampTo({ min, max }: Range, value: number): number {
  return Math.min(max, Math.max(min, value));
}

// ----- A escala do jogador --------------------------------------------------------------------

export const LEVEL_MAX = 100;
/** O volume que vale 100: tão alto quanto os jogos mais altos. */
const LOUDEST_LUFS = -10;
/** Quantos dB a menos soam como metade do volume. */
const HALVING_DB = 10;
/** Daqui para baixo é silêncio: a norma de volume (EBU R 128) nem conta, e é o que o motor diz de um jogo mudo. */
const SILENCE_LUFS = -70;

/** Onde um volume fica na escala, sem arredondar: `−20 LUFS` é 50. */
export function toLevel(lufs: number): number {
  if (lufs <= SILENCE_LUFS) return 0;
  return Math.min(LEVEL_MAX, LEVEL_MAX * 2 ** ((lufs - LOUDEST_LUFS) / HALVING_DB));
}

/** O número que o jogador vê. */
export function levelOf(lufs: number): number {
  return Math.round(toLevel(lufs));
}

/** O volume de um número: 50 é `−20 LUFS`. */
export function toLufs(level: number): number {
  return LOUDEST_LUFS + HALVING_DB * Math.log2(level / LEVEL_MAX);
}

/** "Seu volume": o mais alto que um jogo pode tocar. */
export const YOUR_VOLUME: Range = { min: 20, max: 90 };

/** O volume do jogador até ele escolher o dele. */
export const DEFAULT_REFERENCE = -20;

/** Os dois lados para onde um volume anda. */
export type Way = "lower" | "higher";

/** De quanto em quanto um volume anda: o passo largo chega logo, e o fino acerta. */
export const STRIDE = { fine: 1, wide: 5 } as const;

/** Um passo para um lado, ou de uma vez até a ponta. */
export interface Step {
  way: Way;
  stride: keyof typeof STRIDE | "end";
}

/** Aonde um passo leva "Seu volume". */
export function levelAfter(level: number, { way, stride }: Step): number {
  const distance = stride === "end" ? LEVEL_MAX : STRIDE[stride];
  return clampTo(YOUR_VOLUME, way === "lower" ? level - distance : level + distance);
}

// ----- O volume de um jogo --------------------------------------------------------------------

/** Um jogo que o Stapes já mediu. */
export type Measured<G> = G & { loudnessLufs: number };

export function isMeasured<G extends { loudnessLufs: number | null }>(game: G): game is Measured<G> {
  return game.loudnessLufs !== null;
}

/** O volume de um jogo, nos números que o jogador vê. */
export interface GameVolume {
  /** O volume que o jogo tem sozinho. */
  original: number;
  /** O volume em que ele toca com o Stapes. */
  playing: number;
  /** O Stapes baixa este jogo? Uma diferença que some no arredondamento não conta. */
  lowered: boolean;
}

/** O volume de agora, com o que o Stapes já tirou. `null` enquanto ele não mediu o jogo. */
export function gameVolume(game: { loudnessLufs: number | null; gainDb: number | null }): GameVolume | null {
  return isMeasured(game) ? volumeWith(game.loudnessLufs, game.gainDb ?? 0) : null;
}

/** O volume de um jogo medido, com um ganho. */
function volumeWith(loudnessLufs: number, gainDb: number): GameVolume {
  const original = levelOf(loudnessLufs);
  const playing = levelOf(loudnessLufs + gainDb);
  return { original, playing, lowered: playing < original };
}

/** Até onde o Stapes baixa um jogo, em dB. Menos que isso, ele pareceria mudo. Nunca o aumenta. */
const GAIN: Range = { min: -40, max: 0 };

/** O ganho de um jogo com um "Seu volume" e um ajuste. A mesma conta do motor (`GainPolicy::gain_for`). */
export function gainFor(loudnessLufs: number, adjustmentDb: number, referenceLufs: number): number {
  return clampTo(GAIN, clampTo(GAIN, referenceLufs - loudnessLufs) + adjustmentDb);
}

/** O número em que um jogo toca sem o ajuste do jogador. */
export function automaticLevel(loudnessLufs: number, referenceLufs: number): number {
  return levelOf(loudnessLufs + gainFor(loudnessLufs, 0, referenceLufs));
}

/** O que define onde um jogo medido toca. */
type Tuned = Measured<{ loudnessLufs: number; adjustmentDb: number }>;

/** O volume em que um jogo medido vai ficar, mesmo enquanto o som ainda desliza até lá. */
export function settledVolume(game: Tuned & { ignored: boolean }, referenceLufs: number): GameVolume {
  return volumeWith(game.loudnessLufs, game.ignored ? 0 : -loweredBy(game, referenceLufs));
}

/** Quantos dB o Stapes tira de um jogo medido. */
export function loweredBy({ loudnessLufs, adjustmentDb }: Tuned, referenceLufs: number): number {
  return -gainFor(loudnessLufs, adjustmentDb, referenceLufs);
}

/** Como fica um jogo medido: o jogador o ajustou, o Stapes o baixa, ou ele já é igual ou mais baixo. */
export type Standing = "adjusted" | "lowered" | "same" | "quieter";

/**
 * Sempre para onde o jogo vai, mesmo enquanto ele ainda desliza até lá. Um ajuste guardado só conta se muda o
 * volume nos números que o jogador vê: ele deixa de mudar quando o "Seu volume" passa do ponto em que ficou.
 */
export function standingOf({ loudnessLufs, adjustmentDb }: Tuned, referenceLufs: number): Standing {
  const automatic = automaticLevel(loudnessLufs, referenceLufs);
  if (levelOf(loudnessLufs + gainFor(loudnessLufs, adjustmentDb, referenceLufs)) !== automatic) return "adjusted";
  if (automatic < levelOf(loudnessLufs)) return "lowered";
  return automatic < levelOf(referenceLufs) ? "quieter" : "same";
}

/** Os jogos que o Stapes já mediu, do mais alto ao mais baixo. */
export function measuredGames<G extends { isGame: boolean; loudnessLufs: number | null }>(games: G[]): Measured<G>[] {
  return games
    .filter((game) => game.isGame)
    .filter(isMeasured)
    .sort((a, b) => b.loudnessLufs - a.loudnessLufs);
}

// ----- O ajuste de um jogo --------------------------------------------------------------------

/** Até onde o ajuste de um jogo vai, em dB. */
export const ADJUSTMENT: Range = { min: -24, max: 24 };

/** Um número em que o volume de um jogo pode parar. */
export interface GameStop {
  level: number;
  /** O ajuste que leva o jogo a este número. */
  adjustmentDb: number;
}

/**
 * As paradas do volume de um jogo, da mais baixa à mais alta: cada número até o original dele, de onde nunca
 * passa. O número que ele teria sozinho é sempre o ajuste zero.
 */
export function gameStops(loudnessLufs: number, referenceLufs: number): GameStop[] {
  const automaticDb = gainFor(loudnessLufs, 0, referenceLufs);
  const automatic = loudnessLufs + automaticDb;
  const original = levelOf(loudnessLufs);
  const adjustments = new Map<number, number>();
  for (let level = 1; level < original; level++) adjustments.set(level, toLufs(level) - automatic);
  adjustments.set(original, -automaticDb);
  adjustments.set(levelOf(automatic), 0);
  const reachable = { min: Math.max(ADJUSTMENT.min, GAIN.min - automaticDb), max: ADJUSTMENT.max };
  return [...adjustments]
    .map(([level, adjustmentDb]) => ({ level, adjustmentDb }))
    .filter(({ adjustmentDb }) => clampTo(reachable, adjustmentDb) === adjustmentDb)
    .sort((a, b) => a.level - b.level);
}

/**
 * Aonde um passo leva, mesmo que o jogo esteja entre duas paradas. `undefined`: ele já está na ponta. O passo
 * largo também para no volume que o jogo teria sozinho e, depois do último múltiplo, vai até a ponta.
 */
export function stopAfter(stops: GameStop[], adjustmentDb: number, { way, stride }: Step): GameStop | undefined {
  const [first, last] = [stops[0], stops.at(-1)];
  if (!first || !last) return undefined;
  // Um ajuste antigo pode ter ficado além da ponta, onde o volume já não muda.
  const from = clampTo({ min: first.adjustmentDb, max: last.adjustmentDb }, adjustmentDb);
  const side = way === "lower" ? -1 : 1;
  const ahead = stops.filter((stop) => (stop.adjustmentDb - from) * side > SAME_DB);
  if (way === "lower") ahead.reverse();
  const isWide = (stop: GameStop) => stop.level % STRIDE.wide === 0 || stop.adjustmentDb === 0;
  switch (stride) {
    case "fine":
      return ahead[0];
    case "wide":
      return ahead.find(isWide) ?? ahead.at(-1);
    case "end":
      return ahead.at(-1);
  }
}

/** Dois ajustes a menos que isto um do outro são o mesmo: a diferença some no arredondamento do motor. */
const SAME_DB = 0.05;

/** A parada mais próxima de um ponto da escala, para quem arrasta. */
export function nearestStop(stops: GameStop[], level: number): GameStop | undefined {
  const distance = (stop: GameStop) => Math.abs(stop.level - level);
  return stops.reduce<GameStop | undefined>(
    (best, stop) => (best && distance(best) <= distance(stop) ? best : stop),
    undefined,
  );
}

/** Por que o volume de um jogo não vai além: já é o original, ou o ajuste acabou. */
export type Limit = "original" | "highest" | "lowest";

/** O que segura o volume na última parada de um lado. */
export function limitOf(stops: GameStop[], loudnessLufs: number, way: Way): Limit {
  if (way === "lower") return "lowest";
  return stops.at(-1)?.level === levelOf(loudnessLufs) ? "original" : "highest";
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
  return {
    original: levelOf(LOUD_GAME_LUFS),
    opening: levelOf(LOUD_GAME_LUFS + blindShieldDb),
    measured: automaticLevel(LOUD_GAME_LUFS, referenceLufs),
  };
}

// ----- O medidor ------------------------------------------------------------------------------

/** Um som: como o jogo o toca, e como o jogador o ouve. */
export interface Sound {
  inputLufs: number;
  outputLufs: number;
}

/** Quantos segmentos do medidor um volume acende. */
export function meterSegments(lufs: number, segments: number): number {
  return Math.round((toLevel(lufs) / LEVEL_MAX) * segments);
}

/** O som que se espera de um jogo medido, ou `null` para um que ninguém mediu. */
export function knownSound(game: { loudnessLufs: number | null; gainDb: number }): Sound | null {
  return isMeasured(game) ? { inputLufs: game.loudnessLufs, outputLufs: game.loudnessLufs + game.gainDb } : null;
}

/** O som de agora de um jogo aberto, ou `null` enquanto o medidor dele não chega. */
export function liveSound(session: SessionView, frame: MeterFrame | null): Sound | null {
  return frame?.session === session.id ? frame : null;
}
