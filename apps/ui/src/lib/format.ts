// Como números e estados viram texto, seguindo a voz do design system.
// O jogador vê o volume de 0 a 100. LUFS e dB só aparecem em "Detalhes técnicos".

import { YOUR_VOLUME, gainFor, gameVolume, isAdjusted, isLouder, toLevel, type GameVolume, type Limit } from "./levels";
import type { ProfileSource, SessionState, SessionView } from "./protocol";

const MINUS = "−";
/** Número e unidade nunca quebram em linhas diferentes. */
const NBSP = " ";
const decimal = new Intl.NumberFormat("pt-BR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const integer = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 0 });

/** O número de um volume, como o jogador vê: `47`. */
export function formatLevel(lufs: number): string {
  return integer.format(toLevel(lufs));
}

/** Um valor técnico com o sinal tipográfico de menos: `−8,6 dB`, `−17,5 LUFS`. */
export function formatTechnical(value: number, unit: "dB" | "LUFS"): string {
  const rounded = Math.round(value * 10) / 10;
  return `${rounded < 0 ? MINUS : ""}${decimal.format(Math.abs(rounded))}${NBSP}${unit}`;
}

/** De onde veio o que o Stapes sabe do jogo. */
export function describeSource(source: ProfileSource): string {
  switch (source.kind) {
    case "community":
      return `Comunidade, ${integer.format(source.measurements)} medições`;
    case "measured":
    case "adjusted":
      return "Medido neste PC";
    case "unknown":
      return "Ainda sem medição";
  }
}

/** Por que um jogo medido toca no volume em que toca. */
export function describeVolume(
  game: { loudnessLufs: number; gainDb: number | null; adjustmentDb: number },
  referenceLufs: number,
): string {
  if (isAdjusted(game, referenceLufs)) return "Ajustado por você";
  const volume = gameVolume(game);
  if (volume?.lowered) return "Baixado até o seu volume";
  return (volume?.playing ?? 0) < Math.round(toLevel(referenceLufs)) ? "Já é mais baixo" : "Já está no seu volume";
}

/** O que o Stapes mudou no volume de um jogo, embaixo do número em que ele toca: `era 87`. */
export function describeChange({ original, lowered }: GameVolume): string {
  return lowered ? `era ${original}` : "original";
}

/** Um jogo em que o jogador desligou a proteção. */
export const UNPROTECTED = "Sem proteção";

/** Um programa da biblioteca Steam que o jogador disse que não é jogo. */
export const NOT_A_GAME = "Não é um jogo";

/** O que o Stapes fez com um jogo aberto, em uma linha abaixo do nome. */
export function describeSession(session: SessionView, referenceLufs: number): string {
  const { loudnessLufs } = session;
  if (session.state.kind === "ignored") return UNPROTECTED;
  if (session.state.kind === "measuring" || loudnessLufs === null) return "Começa baixo até ser medido";
  if (session.state.kind === "adjusting") return "Acabou de ser medido";
  return describeVolume({ ...session, loudnessLufs }, referenceLufs);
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

/** Por que o volume de um jogo não vai além, em duas linhas: o fato e o motivo. */
export const LIMITS: Record<Limit, [string, string]> = {
  original: ["Este é o volume original do jogo.", "O Stapes nunca aumenta além dele."],
  highest: ["Este é o máximo do ajuste.", "O original deste jogo é alto demais."],
  lowest: ["Este é o mínimo do ajuste.", "Abaixo disso, quase não dá para ouvir."],
};

/** O volume em que um jogo toca sem o ajuste do jogador. */
export function formatAutomatic(loudnessLufs: number, referenceLufs: number): string {
  return formatLevel(loudnessLufs + gainFor(loudnessLufs, 0, referenceLufs));
}

/** O que o Stapes sabe de um jogo, para dizer o que muda nele. */
interface KnownGame {
  loudnessLufs: number | null;
  adjustmentDb: number;
}

const NOTHING_CHANGES = "Hoje nada muda, porque ele já é mais baixo.";

/** O que muda ao desligar a proteção de um jogo, uma frase por linha. */
export function describeTurningOff(game: KnownGame, referenceLufs: number, playing: boolean): [string, string] {
  const { loudnessLufs } = game;
  if (loudnessLufs === null) {
    return [
      playing ? "O jogo volta ao volume original agora." : "Ele vai tocar no volume original.",
      "Ainda não foi medido e pode ser alto demais.",
    ];
  }
  const level = formatLevel(loudnessLufs);
  const warning = "Se um dia abrir alto demais, o Stapes não baixa.";
  if (isLouder(loudnessLufs, referenceLufs)) {
    const louder = describeLouder(loudnessLufs - referenceLufs);
    return [`${playing ? `Sobe para ${level} agora` : `Vai tocar em ${level}`}, ${louder}.`, warning];
  }
  if (isAdjusted(game, referenceLufs)) return [`Ele volta a tocar em ${level}, sem o seu ajuste.`, warning];
  return [NOTHING_CHANGES, warning];
}

/** O que muda ao ligar de novo a proteção de um jogo, uma frase por linha. */
export function describeTurningOn(game: KnownGame, referenceLufs: number, playing: boolean): [string, string] {
  const { loudnessLufs, adjustmentDb } = game;
  if (loudnessLufs === null) {
    return [
      playing ? "Ele baixa agora, até ser medido." : "Ele abre mais baixo até ser medido.",
      "Depois, nunca passa do seu volume.",
    ];
  }
  const gainDb = gainFor(loudnessLufs, adjustmentDb, referenceLufs);
  const always = "Se um dia abrir alto demais, o Stapes baixa.";
  if (!gameVolume({ loudnessLufs, gainDb })?.lowered) return [NOTHING_CHANGES, always];
  const level = formatLevel(loudnessLufs + gainDb);
  const reason = isAdjusted(game, referenceLufs) ? "com o seu ajuste" : "no seu volume";
  return [`${playing ? `Baixa para ${level} agora` : `Vai tocar em ${level}`}, ${reason}.`, always];
}

/** O que acontece depois de "Medir de novo", uma frase por linha. */
export function describeRemeasuring(playing: boolean): [string, string] {
  return [
    playing ? "O volume de agora vale até o jogo fechar." : "Use se você mudou o volume dentro do jogo.",
    "Na próxima vez, ele abre baixo até ser medido.",
  ];
}

/** O que muda ao dizer que algo não é um jogo, uma frase por linha. A segunda é o caminho de volta. */
export function describeRemoving(playing: boolean): [string, string] {
  return [
    playing ? "O som dele volta ao volume original agora." : "O Stapes não mexe mais no som dele.",
    "Ele fica guardado em “Não são jogos”.",
  ];
}

/** O que muda ao dizer que algo é mesmo um jogo, uma frase por linha. */
export function describeBringingBack(ignored: boolean): [string, string] {
  return [
    "Ele aparece de novo com os outros jogos.",
    ignored ? "A proteção dele continua desligada." : "Se for alto demais, o Stapes baixa.",
  ];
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

/** O estado escrito, como no StatusText do design system. */
export function describeState(state: SessionState): { text: string; tone: "on" | "wait" | "idle" } {
  switch (state.kind) {
    case "protecting":
    case "adjusting":
      return { text: "Protegendo", tone: "on" };
    case "measuring":
      return { text: "Medindo", tone: "wait" };
    case "ignored":
      return { text: "Em espera", tone: "idle" };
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
