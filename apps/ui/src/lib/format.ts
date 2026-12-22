// Como números e estados viram texto, seguindo a voz do design system.
// O jogador vê o volume de 0 a 100. LUFS e dB só aparecem em "Detalhes".

import type { Game } from "./game";
import {
  YOUR_VOLUME,
  isMeasured,
  loweredBy,
  standingOf,
  type GameVolume,
  type Limit,
  type Measured,
  type Standing,
} from "./levels";
import type { SessionView } from "./protocol";

const MINUS = "−";
/** Número e unidade nunca quebram em linhas diferentes. */
const NBSP = "\u00a0";
const decimal = new Intl.NumberFormat("pt-BR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

// ----- Números --------------------------------------------------------------------------------

/** Um valor técnico com o sinal tipográfico de menos: `−8,6 dB`, `−17,5 LUFS`. */
export function formatTechnical(value: number, unit: "dB" | "LUFS"): string {
  const rounded = Math.round(value * 10) / 10;
  return `${rounded < 0 ? MINUS : ""}${decimal.format(Math.abs(rounded))}${NBSP}${unit}`;
}

/** O que o Stapes mudou no volume de um jogo, embaixo do número em que ele toca: `era 87`. */
export function describeChange({ original, lowered }: GameVolume): string {
  return lowered ? `era ${original}` : "original";
}

/** Quanto mais alto soa um som com estes dB a mais, em palavras: `umas duas vezes mais alto`. */
export function describeLouder(db: number): string {
  const times = 2 ** (db / 10);
  if (times < 1.35) return "um pouco mais alto";
  if (times < 1.75) return "uma vez e meia mais alto";
  if (times < 2.25) return "umas duas vezes mais alto";
  if (times < 2.75) return "duas vezes e meia mais alto";
  if (times < 3.5) return "umas três vezes mais alto";
  return "mais de três vezes mais alto";
}

/** O que um número da escala quer dizer, comparado com os jogos mais altos. Cabe numa linha. */
export function describeLevel(level: number): string {
  if (level <= YOUR_VOLUME.min) return "O mínimo, um quinto dos mais altos";
  if (level >= YOUR_VOLUME.max) return "O máximo, quase como os mais altos";
  if (level >= 80) return "Quase tão alto quanto os mais altos";
  return `${shareOfLoudest(level)} do volume dos mais altos`;
}

function shareOfLoudest(level: number): string {
  if (level < 23) return "Um quinto";
  if (level < 30) return "Um quarto";
  if (level < 37) return "Um terço";
  if (level < 46) return "Menos da metade";
  if (level < 55) return "Metade";
  if (level < 63) return "Mais da metade";
  if (level < 71) return "Dois terços";
  return "Três quartos";
}

// ----- Um jogo --------------------------------------------------------------------------------

/** Um jogo em que o jogador desligou a proteção. */
export const UNPROTECTED = "Sem proteção";
/** Um programa da biblioteca Steam que o jogador disse que não é jogo. */
export const NOT_A_GAME = "Não é um jogo";
/** Um jogo que ninguém mediu ainda, ao abrir. */
export const OPENS_LOW = "Começa baixo até ser medido";
export const UNMEASURED = "Ainda sem medição";

const STANDINGS: Record<Standing, string> = {
  adjusted: "Ajustado por você",
  lowered: "Baixado até o seu volume",
  same: "Já está no seu volume",
  quieter: "Já é mais baixo",
};

/** Por que um jogo medido toca no volume em que toca. */
export function describeVolume(game: Measured<{ loudnessLufs: number; adjustmentDb: number }>, referenceLufs: number): string {
  return STANDINGS[standingOf(game, referenceLufs)];
}

/** O que o Stapes faz com um jogo aberto, numa linha embaixo do nome. */
export function describeOpenGame(game: Game, referenceLufs: number): string {
  if (game.ignored) return UNPROTECTED;
  return isMeasured(game) ? describeVolume(game, referenceLufs) : OPENS_LOW;
}

/**
 * O volume de um jogo explicado em duas frases, uma por linha. Sempre duas: mudar o volume não empurra o que
 * vem embaixo. `null` no lugar da segunda é o caminho de volta de um jogo ajustado.
 */
export function explainVolume(game: Game, referenceLufs: number): [string, string | null] {
  if (game.ignored) return ["A proteção está desligada.", "O jogo toca no volume original."];
  if (game.remeasuresNextTime) return ["Este volume vale até o jogo fechar.", "Na próxima vez, o Stapes mede de novo."];
  if (game.measuring) return ["O jogo fica mais baixo até ser medido.", "Carregamento e silêncio não contam."];
  if (!isMeasured(game)) return ["O jogo abre mais baixo até ser medido.", "Depois, nunca passa do seu volume."];
  switch (standingOf(game, referenceLufs)) {
    case "adjusted":
      return ["Você ajustou o volume deste jogo.", null];
    case "lowered":
      return ["Baixado até o seu volume.", `Sem isso, seria ${describeLouder(loweredBy(game, referenceLufs))}.`];
    case "same":
      return ["Já está no seu volume.", "O Stapes não precisa mexer nele."];
    case "quieter":
      return ["Já é mais baixo que o seu volume.", "O Stapes nunca aumenta o som de um jogo."];
  }
}

/** Por que o volume de um jogo não vai além, em duas linhas: o fato e o motivo. */
export const LIMITS: Record<Limit, [string, string]> = {
  original: ["Este é o volume original do jogo.", "O Stapes nunca aumenta além dele."],
  highest: ["Este é o máximo do ajuste.", "O original deste jogo é alto demais."],
  lowest: ["Este é o mínimo do ajuste.", "Abaixo disso, quase não dá para ouvir."],
};

// ----- O Stapes -------------------------------------------------------------------------------

/** O estado escrito, e se ele acende as barras: protegendo, quase lá, ou parado. */
export interface Status {
  text: string;
  tone: "on" | "wait" | "idle";
}

/** O que o Stapes faz agora: o que ele faz com o jogo aberto, se há um. */
export function describeStatus(session: SessionView | undefined): Status {
  switch (session?.state.kind) {
    case "protecting":
      return { text: "Protegendo", tone: "on" };
    case "measuring":
      return { text: "Medindo", tone: "wait" };
    default:
      return { text: "Em espera", tone: "idle" };
  }
}

// ----- Texto e tempo --------------------------------------------------------------------------

/** Com a primeira letra maiúscula, para começar uma linha. */
export function startLine(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

const ago = new Intl.RelativeTimeFormat("pt-BR");

/** Hoje às 21:12, ontem, há 3 dias, há 2 semanas, há 5 meses. */
export function describeWhen(lastSeenMs: number, nowMs: number): string {
  const day = 24 * 60 * 60 * 1000;
  const startOfToday = new Date(nowMs).setHours(0, 0, 0, 0);
  if (lastSeenMs >= startOfToday) {
    const time = new Date(lastSeenMs).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
    return `hoje às ${time}`;
  }
  if (lastSeenMs >= startOfToday - day) return "ontem";
  const days = Math.ceil((startOfToday - lastSeenMs) / day);
  if (days < 7) return ago.format(-days, "day");
  if (days < 30) return ago.format(-Math.floor(days / 7), "week");
  if (days < 365) return ago.format(-Math.floor(days / 30), "month");
  return ago.format(-Math.floor(days / 365), "year");
}
