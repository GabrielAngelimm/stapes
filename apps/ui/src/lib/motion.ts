// Mudanças de tela que se movem: a tela antiga e a nova se fundem, do jeito que o CSS de cada
// tipo manda (`:active-view-transition-type`). Com o movimento reduzido no Windows, ou sem
// suporte, a mudança acontece de uma vez.

import { flushSync } from "svelte";

/** O que muda, e por isso como se move. */
export type Change = "section" | "theme" | "close";

export function stillScreen(): boolean {
  return matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** Faz `update` dentro de uma transição de vista do tipo `change`. */
export function moveTo(change: Change, update: () => void): void {
  if (stillScreen() || !document.startViewTransition) {
    update();
    return;
  }
  document.startViewTransition({ update: () => flushSync(update), types: [change] });
}
