// As regras de volume que as telas compartilham. Os limites espelham os de `stapes-core`
// (`policy.rs`): o motor também os aplica, então aqui servem só para os controles.

import type { MeterFrame, SessionView } from "./protocol";

export interface Range {
  min: number;
  max: number;
  step: number;
}

/** Ajuste fino de um jogo, em dB. */
export const ADJUSTMENT: Range = { min: -12, max: 6, step: 0.5 };
/** A referência do jogador, em LUFS. */
export const REFERENCE: Range = { min: -30, max: -12, step: 1 };
/** O volume da primeira abertura, em dB. */
export const BLIND_SHIELD: Range = { min: -24, max: -6, step: 1 };

/** O que as telas mostram até o estado do motor chegar. */
export const DEFAULT_REFERENCE = -21;
export const DEFAULT_BLIND_SHIELD = -12;

/** A escala do medidor, em LUFS. Cada segmento vale 1 dB. */
export const METER_FLOOR = -40;
export const METER_CEILING = -6;
export const METER_SEGMENTS = METER_CEILING - METER_FLOOR;

/** Quantos segmentos do medidor um volume acende. */
export function meterSegments(lufs: number): number {
  return Math.min(METER_SEGMENTS, Math.max(0, Math.round(lufs - METER_FLOOR)));
}

/** O valor mais próximo dentro do intervalo. */
export function clampTo({ min, max }: Range, value: number): number {
  return Math.min(max, Math.max(min, value));
}

/** O Stapes está cortando o jogo? Um ganho que o mostrador arredonda para 0,0 dB não é corte. */
export function isCut(gainDb: number | null): boolean {
  return gainDb !== null && Math.round(gainDb * 10) < 0;
}

/** O que o medidor do jogo aberto mostra: o som de agora, ou o volume conhecido enquanto não chega. */
export function sessionLevels(
  session: SessionView,
  frame: MeterFrame | null,
): { inputLufs: number; outputLufs: number } {
  if (frame?.session === session.id) return { inputLufs: frame.inputLufs, outputLufs: frame.outputLufs };
  const inputLufs = session.loudnessLufs ?? METER_FLOOR;
  return { inputLufs, outputLufs: inputLufs + session.gainDb };
}
