// O que dá para fazer com um jogo. Cada ação diz o que faz e pergunta antes, com o que muda para aquele jogo.

import { NOT_A_GAME, describeLouder } from "./format";
import type { Game } from "./game";
import { isMeasured, levelOf, loweredBy, standingOf, type Measured } from "./levels";

/** Cada ação tem o nome do pedido dela ao motor (`protocol.ts`). */
export type Action = "ignore" | "protect" | "remeasure" | "notAGame" | "isAGame";

interface Words {
  name: string;
  /** O que ela faz, embaixo do nome. */
  about: string;
  question: string;
  /** O verbo do botão que confirma. */
  confirm: string;
}

export const ACTIONS: Record<Action, Words> = {
  ignore: {
    name: "Desligar a proteção",
    about: "O jogo toca no volume original",
    question: "Desligar a proteção deste jogo?",
    confirm: "Desligar",
  },
  protect: {
    name: "Ligar a proteção",
    about: "O Stapes volta a baixar, se for alto",
    question: "Ligar a proteção deste jogo?",
    confirm: "Ligar",
  },
  remeasure: {
    name: "Medir de novo",
    about: "Se você mudou o som dentro do jogo",
    question: "Medir este jogo de novo?",
    confirm: "Medir de novo",
  },
  notAGame: {
    name: NOT_A_GAME,
    about: "Sai da biblioteca",
    question: "Tirar da biblioteca?",
    confirm: "Tirar",
  },
  isAGame: {
    name: "É um jogo",
    about: "Volta para a biblioteca",
    question: "Trazer para a biblioteca?",
    confirm: "Trazer",
  },
};

/** Por que não dá para fazer isto agora, ou `null` se dá. */
export function blockedBy(action: Action, game: Game): string | null {
  if (action !== "remeasure") return null;
  if (game.ignored) return "Só com a proteção ligada";
  if (game.remeasuresNextTime) return "Fica para a próxima vez que abrir";
  return isMeasured(game) ? null : "Ainda não foi medido";
}

/** O que muda para este jogo, em duas frases, uma por linha. */
export function consequences(action: Action, game: Game, referenceLufs: number): [string, string] {
  switch (action) {
    case "ignore":
      return turningOff(game, referenceLufs);
    case "protect":
      return turningOn(game, referenceLufs);
    case "remeasure":
      return [
        game.playing ? "O volume de agora vale até o jogo fechar." : "Use se você mudou o volume dentro do jogo.",
        "Na próxima vez, ele abre baixo até ser medido.",
      ];
    case "notAGame":
      return [
        game.playing ? "O som dele volta ao volume original agora." : "O Stapes não mexe mais no som dele.",
        "Ele fica guardado em “Não são jogos”.",
      ];
    case "isAGame":
      return [
        "Ele aparece de novo com os outros jogos.",
        game.ignored ? "A proteção dele continua desligada." : "Se for alto demais, o Stapes baixa.",
      ];
  }
}

function turningOff(game: Game, referenceLufs: number): [string, string] {
  if (!isMeasured(game)) {
    return [
      game.playing ? "O jogo volta ao volume original agora." : "Ele vai tocar no volume original.",
      "Ainda não foi medido e pode ser alto demais.",
    ];
  }
  const warning = "Se um dia abrir alto demais, o Stapes não baixa.";
  const { original, protectedLevel, lowered } = withAndWithout(game, referenceLufs);
  if (protectedLevel === original) return [nothingChanges(game, referenceLufs), warning];
  const change = game.playing ? `Sobe para ${original} agora` : `Vai tocar em ${original}`;
  return [`${change}, ${describeLouder(lowered)}.`, warning];
}

function turningOn(game: Game, referenceLufs: number): [string, string] {
  if (!isMeasured(game)) {
    return [
      game.playing ? "Ele baixa agora, até ser medido." : "Ele abre mais baixo até ser medido.",
      "Depois, nunca passa do seu volume.",
    ];
  }
  const always = "Se um dia abrir alto demais, o Stapes baixa.";
  const { original, protectedLevel } = withAndWithout(game, referenceLufs);
  if (protectedLevel === original) return [nothingChanges(game, referenceLufs), always];
  const change = game.playing ? `Baixa para ${protectedLevel} agora` : `Vai tocar em ${protectedLevel}`;
  const reason = standingOf(game, referenceLufs) === "adjusted" ? "com o seu ajuste" : "no seu volume";
  return [`${change}, ${reason}.`, always];
}

/** Onde o jogo toca sem a proteção e com ela, e quantos dB ela tira. */
function withAndWithout(game: Measured<Game>, referenceLufs: number) {
  const lowered = loweredBy(game, referenceLufs);
  return {
    original: levelOf(game.loudnessLufs),
    protectedLevel: levelOf(game.loudnessLufs - lowered),
    lowered,
  };
}

/** Com a proteção ligada ou desligada, o jogo toca igual. */
function nothingChanges(game: Measured<Game>, referenceLufs: number): string {
  switch (standingOf(game, referenceLufs)) {
    case "adjusted":
      return "Hoje nada muda. Você o deixou no original.";
    case "same":
      return "Hoje nada muda. Ele já está no seu volume.";
    default:
      return "Hoje nada muda. Ele já é mais baixo.";
  }
}
