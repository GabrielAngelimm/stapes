// As imagens de um jogo vêm do cache da Steam: uma pode não existir, e o arquivo pode sumir.

import { fileUrl } from "./native";

export interface GameImage {
  /** O endereço para mostrar, ou `null` se nenhuma abre. */
  readonly url: string | null;
  /** A imagem não abriu: entra a próxima. */
  fail(): void;
}

/** A primeira destas imagens que abrir. */
export function gameImage(paths: () => (string | null)[]): GameImage {
  let broken = $state.raw<string[]>([]);
  const path = $derived(paths().find((path) => path !== null && !broken.includes(path)) ?? null);
  return {
    get url() {
      return path === null ? null : fileUrl(path);
    },
    fail() {
      if (path !== null) broken = [...broken, path];
    },
  };
}

/** A última arte aberta com antecedência: enquanto está aqui, ela continua na memória. */
let ahead: HTMLImageElement | null = null;

/** Abre a arte de um jogo antes do clique, quando o mouse chega nele: ela já voa pronta. */
export function openAhead(path: string | null): void {
  if (path === null || ahead?.src === fileUrl(path)) return;
  ahead = new Image();
  ahead.src = fileUrl(path);
}

/**
 * Mostra a imagem só quando ela termina de carregar, com a classe `st-reveal` do kit. Uma imagem
 * que já estava pronta aparece na hora.
 */
export function reveal(image: HTMLImageElement): void {
  const show = () => image.classList.add("ready");
  if (image.complete && image.naturalWidth > 0) show();
  else image.addEventListener("load", show, { once: true });
}
