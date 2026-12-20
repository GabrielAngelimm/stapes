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

/** De onde a próxima mudança se espalha: o centro deste elemento, com o raio que cobre a janela. */
export function spreadFrom(element: Element): void {
  const box = element.getBoundingClientRect();
  const [x, y] = [box.left + box.width / 2, box.top + box.height / 2];
  const { style } = document.documentElement;
  style.setProperty("--spread-x", `${x}px`);
  style.setProperty("--spread-y", `${y}px`);
  style.setProperty("--spread", `${Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y))}px`);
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

/** Uma pergunta que sobe da borda de baixo, por cima do que está na tela, sem empurrar nada. */
export function sheet(_node: Element): TransitionConfig {
  return {
    duration: stillScreen() ? 0 : 260,
    easing: cubicOut,
    css: (_shown, hidden) => `transform: translateY(${hidden * 100}%)`,
  };
}

/** Aparece e some no lugar. */
export function fade(_node: Element, { duration = 200 }: { duration?: number } = {}): TransitionConfig {
  return { duration: stillScreen() ? 0 : duration, css: (shown) => `opacity: ${shown}` };
}
