// O movimento da janela principal diz onde cada coisa está. As seções ficam uma embaixo da outra,
// como no menu: descer nele traz a página de baixo. O detalhe de um jogo é uma gaveta à direita, e
// a capa do jogo viaja da lista até ela. Cada tipo de mudança tem o próprio CSS no kit
// (`:active-view-transition-type`). Com o movimento reduzido no Windows, ou sem suporte, a
// mudança acontece de uma vez.

import { flushSync } from "svelte";
import { cubicOut } from "svelte/easing";
import type { TransitionConfig } from "svelte/transition";

/** O que muda, e por isso como se move: a página desce ou sobe no menu, a gaveta abre ou fecha. */
export type Change = "down" | "up" | "open" | "close" | "theme";

/** A capa de um jogo na lista. Na gaveta, a arte grande já é a outra ponta da viagem. */
interface Cover {
  /** A capa de onde a arte sai, antes da mudança. */
  from?: HTMLElement | null;
  /** A capa para onde a arte volta, procurada depois da mudança. */
  to?: () => HTMLElement | null;
}

export function stillScreen(): boolean {
  return matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** Faz `update` dentro de uma transição de vista com estes tipos. */
export function moveTo(changes: Change[], update: () => void, cover: Cover = {}): void {
  if (stillScreen() || !document.startViewTransition) {
    update();
    return;
  }
  const art = (element: HTMLElement | null | undefined, name: "art" | "") => {
    if (element) element.style.viewTransitionName = name;
  };
  let landed: HTMLElement | null | undefined;
  art(cover.from, "art");
  const transition = document.startViewTransition({
    update: () => {
      flushSync(update);
      art(cover.from, "");
      landed = cover.to?.();
      art(landed, "art");
    },
    types: changes,
  });
  void transition.finished.finally(() => art(landed, ""));
}

/** Uma pergunta que sobe por cima do que está na tela, sem empurrar nada. */
export function sheet(_node: Element): TransitionConfig {
  return {
    duration: stillScreen() ? 0 : 200,
    easing: cubicOut,
    css: (shown, hidden) => `opacity: ${shown}; transform: translateY(${hidden * 16}px)`,
  };
}
