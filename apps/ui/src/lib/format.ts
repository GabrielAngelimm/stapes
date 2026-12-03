// Como números e estados viram texto, seguindo a voz do design system:
// vírgula decimal, sinal tipográfico de menos (U+2212) e unidade sempre junto.

import type { ProfileSource, SessionState } from "./protocol";

const MINUS = "−";
const decimal = new Intl.NumberFormat("pt-BR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const integer = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 0 });

/** `−8,6 dB`, `+0,5 dB`, `0,0 dB`. */
export function formatGain(db: number): string {
  const rounded = Math.round(db * 10) / 10;
  if (rounded === 0) return "0,0 dB";
  const sign = rounded < 0 ? MINUS : "+";
  return `${sign}${decimal.format(Math.abs(rounded))} dB`;
}

/** Ajuste fino, sempre com sinal: `+0,0 dB`, `−1,5 dB`. */
export function formatAdjustment(db: number): string {
  return Math.round(db * 10) === 0 ? "+0,0 dB" : formatGain(db);
}

/** Só o número do ganho, para o mostrador grande: `−8,6`. */
export function formatGainValue(db: number): string {
  return formatGain(db).replace(" dB", "");
}

/** Um corte ou aumento sem sinal, no meio de uma frase: `1,5 dB`. */
export function formatAmount(db: number): string {
  return `${decimal.format(Math.abs(db))} dB`;
}

/** Só o número inteiro, para escalas: `−21`. */
export function formatLufsNumber(lufs: number): string {
  const rounded = Math.round(lufs);
  return `${rounded < 0 ? MINUS : ""}${integer.format(Math.abs(rounded))}`;
}

/** `−21 LUFS`. */
export function formatLufs(lufs: number): string {
  return `${formatLufsNumber(lufs)} LUFS`;
}

/** Só o número, para colunas de tabela: `−17,5`. */
export function formatLufsValue(lufs: number): string {
  const rounded = Math.round(lufs * 10) / 10;
  return `${rounded < 0 ? MINUS : ""}${decimal.format(Math.abs(rounded))}`;
}

/** Escala do medidor, em LUFS e em segmentos. */
export const METER_FLOOR = -40;
export const METER_CEILING = -6;
const METER_SEGMENTS = 32;

/** Onde um volume cai na escala do medidor, de 0 a 1, no segmento mais próximo. */
export function meterPosition(lufs: number): number {
  const linear = (lufs - METER_FLOOR) / (METER_CEILING - METER_FLOOR);
  const clamped = Math.min(1, Math.max(0, linear));
  return Math.round(clamped * METER_SEGMENTS) / METER_SEGMENTS;
}

/** Linha de origem abaixo do nome do jogo. `short` é para as listas, onde o espaço é menor. */
export function describeSource(source: ProfileSource, short = false): string {
  switch (source.kind) {
    case "community":
      return `${short ? "Comunidade" : "Perfil da comunidade"} · ${integer.format(source.measurements)} medições`;
    case "measured":
      return "Sua medição";
    case "adjusted":
      return "Seu ajuste";
    case "unknown":
      return short ? "Ainda sem medição" : "Primeira vez · escudo cego";
  }
}

/** O estado escrito, como no StatusText do design system. */
export function describeState(state: SessionState): { text: string; tone: "on" | "wait" | "idle" } {
  switch (state.kind) {
    case "protecting":
    case "adjusting":
      return { text: "Protegendo", tone: "on" };
    case "measuring":
      return { text: `Medindo · ${state.heardSeconds} de ${state.neededSeconds} s`, tone: "wait" };
    case "paused":
      return { text: "Pausado", tone: "idle" };
  }
}

/** Ontem, há 3 dias, hoje às 21:12. */
export function describeWhen(lastSeenMs: number, nowMs: number): string {
  const day = 24 * 60 * 60 * 1000;
  const startOfToday = new Date(nowMs).setHours(0, 0, 0, 0);
  if (lastSeenMs >= startOfToday) {
    const time = new Date(lastSeenMs).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
    return `hoje, ${time}`;
  }
  if (lastSeenMs >= startOfToday - day) return "ontem";
  const days = Math.ceil((startOfToday - lastSeenMs) / day);
  return `há ${days} dias`;
}
