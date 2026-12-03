// Como números e estados viram texto, seguindo a voz do design system:
// vírgula decimal, sinal tipográfico de menos (U+2212) e unidade sempre junto.

import { isCut } from "./levels";
import type { ProfileSource, SessionState, SessionView } from "./protocol";

const MINUS = "−";
/** Número e unidade nunca quebram em linhas diferentes. */
const NBSP = " ";
const decimal = new Intl.NumberFormat("pt-BR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const compact = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 1 });
const integer = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 0 });

/** `−8,6 dB`, `+0,5 dB`, `0,0 dB`. */
export function formatGain(db: number): string {
  const rounded = Math.round(db * 10) / 10;
  if (rounded === 0) return `0,0${NBSP}dB`;
  const sign = rounded < 0 ? MINUS : "+";
  return `${sign}${decimal.format(Math.abs(rounded))}${NBSP}dB`;
}

/** Ajuste fino, sempre com sinal: `+0,0 dB`, `−1,5 dB`. */
export function formatAdjustment(db: number): string {
  return Math.round(db * 10) === 0 ? `+0,0${NBSP}dB` : formatGain(db);
}

/** Só o número do ganho, para o mostrador grande: `−8,6`. */
export function formatGainValue(db: number): string {
  return formatGain(db).replace(`${NBSP}dB`, "");
}

/** Um corte ou aumento sem sinal, no meio de uma frase: `1,5 dB`. */
export function formatAmount(db: number): string {
  return `${decimal.format(Math.abs(db))}${NBSP}dB`;
}

/** Um valor redondo de uma regra, no meio de uma frase: `4 dB`. */
export function formatWholeDb(db: number): string {
  return `${compact.format(Math.abs(db))}${NBSP}dB`;
}

/** Só o número inteiro, para escalas: `−21`. */
export function formatLufsNumber(lufs: number): string {
  const rounded = Math.round(lufs);
  return `${rounded < 0 ? MINUS : ""}${integer.format(Math.abs(rounded))}`;
}

/** `−21 LUFS`. */
export function formatLufs(lufs: number): string {
  return `${formatLufsNumber(lufs)}${NBSP}LUFS`;
}

/** Só o número, para colunas de tabela: `−17,5`. */
export function formatLufsValue(lufs: number): string {
  const rounded = Math.round(lufs * 10) / 10;
  return `${rounded < 0 ? MINUS : ""}${decimal.format(Math.abs(rounded))}`;
}

/** De onde veio o que o Stapes sabe do jogo. */
export function describeSource(source: ProfileSource): string {
  switch (source.kind) {
    case "community":
      return `Perfil da comunidade, ${integer.format(source.measurements)} medições`;
    case "measured":
      return "Medido neste PC";
    case "adjusted":
      return "Com o seu ajuste fino";
    case "unknown":
      return "Ainda sem medição";
  }
}

/** O que o Stapes fez com um jogo aberto, em uma linha abaixo do nome. */
export function describeSession(session: SessionView): string {
  return session.state.kind === "measuring" ? "Começa baixo até ser medido" : describeSource(session.source);
}

/** A legenda ao lado do ganho de um jogo. */
export function describeGain(gainDb: number, measuring: boolean): string {
  if (measuring) return "enquanto mede";
  return isCut(gainDb) ? "cortados do jogo" : "sem corte";
}

/** O estado escrito, como no StatusText do design system. */
export function describeState(state: SessionState): { text: string; tone: "on" | "wait" | "idle" } {
  switch (state.kind) {
    case "protecting":
    case "adjusting":
      return { text: "Protegendo", tone: "on" };
    case "measuring":
      return { text: "Medindo", tone: "wait" };
    case "paused":
      return { text: "Pausado", tone: "idle" };
  }
}

/** Com a primeira letra maiúscula, para começar uma linha. */
export function startLine(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** Ontem, há 3 dias, hoje às 21:12. */
export function describeWhen(lastSeenMs: number, nowMs: number): string {
  const day = 24 * 60 * 60 * 1000;
  const startOfToday = new Date(nowMs).setHours(0, 0, 0, 0);
  if (lastSeenMs >= startOfToday) {
    const time = new Date(lastSeenMs).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
    return `hoje às ${time}`;
  }
  if (lastSeenMs >= startOfToday - day) return "ontem";
  const days = Math.ceil((startOfToday - lastSeenMs) / day);
  return `há ${days} dias`;
}
