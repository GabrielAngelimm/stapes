// Uma imagem de um jogo, do cache da Steam: pode não existir, e o arquivo pode sumir.

import { convertFileSrc, isTauri } from "@tauri-apps/api/core";

export interface GameImage {
  /** O endereço para mostrar, ou `null` se não há imagem que abra. */
  readonly url: string | null;
  /** A imagem não abriu: some, até o jogo ter outra. */
  fail(): void;
}

/** `path` é um caminho local no app e um endereço da web no navegador (desenvolvimento). */
export function gameImage(path: () => string | null): GameImage {
  let failed = $state<string | null>(null);
  const url = $derived.by(() => {
    const wanted = path();
    if (wanted === null || wanted === failed) return null;
    return isTauri() ? convertFileSrc(wanted) : wanted;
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
