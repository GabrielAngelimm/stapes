// Uma imagem de um jogo, do cache da Steam: pode não existir, e o arquivo pode sumir.

import { convertFileSrc, isTauri } from "@tauri-apps/api/core";

export interface GameImage {
  /** O endereço para mostrar, ou `null` se não há imagem que abra. */
  readonly url: string | null;
  /** A imagem não abriu: some, até o jogo ter outra. */
  fail(): void;
}

/** O endereço que a janela abre: no app, o caminho local passa pelo Tauri. */
const address = (path: string) => (isTauri() ? convertFileSrc(path) : path);

/** A última arte aberta com antecedência: enquanto está aqui, ela continua na memória. */
let ahead: HTMLImageElement | null = null;

/** Abre a arte de um jogo antes do clique, quando o mouse chega nele: ela já voa pronta. */
export function openAhead(path: string | null): void {
  if (path === null || ahead?.src === address(path)) return;
  ahead = new Image();
  ahead.src = address(path);
}

/** `path` é um caminho local no app e um endereço da web no navegador (desenvolvimento). */
export function gameImage(path: () => string | null): GameImage {
  let failed = $state<string | null>(null);
  const url = $derived.by(() => {
    const wanted = path();
    return wanted === null || wanted === failed ? null : address(wanted);
  });
  return {
    get url() {
      return url;
    },
    fail: () => (failed = path()),
  };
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
