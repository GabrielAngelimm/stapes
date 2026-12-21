// O movimento da janela principal diz onde cada coisa está. As seções ficam uma embaixo da outra,
// como no menu: descer nele traz a página de baixo. O detalhe de um jogo é uma gaveta à direita, e
// a capa do jogo voa da lista até ela. Com a gaveta já aberta, só o conteúdo dela se dissolve no do
// outro jogo. Cada tipo de mudança tem o próprio CSS no kit
// (`:active-view-transition-type`). Com o movimento reduzido no Windows, a mudança acontece de
// uma vez.

import { flushSync } from "svelte";
import type { AnimationConfig } from "svelte/animate";
import { cubicOut } from "svelte/easing";
import type { TransitionConfig } from "svelte/transition";

/**
 * O que muda, e por isso como se move: a página desce ou sobe no menu, a gaveta abre ou fecha, a
 * gaveta aberta troca de jogo, ou a janela inteira se dissolve em outra, como ao trocar de tema. Na
 * apresentação, as palavras andam para o passo seguinte ou voltam, e o medidor voa para o painel da
 * bandeja (`dock`).
 */
export type Change = "down" | "up" | "open" | "close" | "swap" | "dissolve" | "next" | "back" | "dock";

/** A arte que aparece com a mudança: o movimento espera por ela, para não começar sem ela. */
export interface ArrivingArt {
  /** A capa de onde ela voa. Sem isso, ela só aparece no lugar. */
  from?: HTMLElement | null;
  /** Procurada depois da mudança, quando o lugar dela já existe. */
  to: () => HTMLElement | null;
}

/** Quanto o voo da capa se curva, em relação à altura que ela sobe ou desce, e até onde. */
const ARC = { share: 0.16, most: 64 } as const;
/** Uma arte que demora mais que isso para abrir não segura o movimento. */
const ART_WAIT_MS = 120;

export function stillScreen(): boolean {
  return matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** A última transição: outro clique no meio do caminho toma o lugar dela. */
let latest: ViewTransition | null = null;
/** Quem voa agora. Só um elemento por vez pode ter o nome, ou o navegador desiste da transição. */
let flying: HTMLElement | null = null;

function fly(element: HTMLElement | null): void {
  if (flying) flying.style.viewTransitionName = "";
  if (element) element.style.viewTransitionName = "art";
  flying = element;
}

/** Faz `update` dentro de uma transição de vista com estes tipos. Termina quando a tela já é a nova. */
export async function moveTo(changes: Change[], update: () => void, art?: ArrivingArt): Promise<void> {
  if (stillScreen()) {
    flushSync(update);
    return;
  }
  let before: ReturnType<typeof gliders> = new Map();
  fly(art?.from ?? null);
  const transition = document.startViewTransition({
    update: async () => {
      before = gliders();
      const start = art?.from?.getBoundingClientRect();
      flushSync(update);
      const landing = art?.to();
      if (!landing) return;
      await opened(landing);
      if (!start || latest !== transition) return;
      fly(landing);
      const climb = Math.abs(landing.getBoundingClientRect().top - start.top);
      document.documentElement.style.setProperty("--arc", `${Math.min(ARC.most, climb * ARC.share)}px`);
    },
    types: changes,
  });
  latest = transition;
  void transition.ready.then(() => glide(before), () => {});
  void transition.finished.finally(() => {
    if (latest === transition) fly(null);
  });
  await transition.updateCallbackDone;
}

/** Onde está cada coisa que anda de lado quando a página muda de largura (`data-glide`). */
function gliders(): Map<HTMLElement, number> {
  const places = new Map<HTMLElement, number>();
  for (const element of document.querySelectorAll<HTMLElement>("[data-glide]")) {
    const { left, width, top, bottom } = element.getBoundingClientRect();
    if (width > 0 && bottom > 0 && top < innerHeight) places.set(element, left);
  }
  return places;
}

/** Cada uma parte de onde estava e desliza até o lugar novo, sem sumir no caminho e no ritmo da gaveta. */
function glide(before: Map<HTMLElement, number>): void {
  const pace = getComputedStyle(document.documentElement);
  const duration = parseFloat(pace.getPropertyValue("--glide")) * 1000;
  const easing = pace.getPropertyValue("--ease-travel");
  for (const [element, left] of before) {
    const now = element.getBoundingClientRect();
    const moved = left - now.left;
    if (now.width === 0 || Math.abs(moved) < 1) continue;
    element.animate([{ transform: `translateX(${moved}px)` }, { transform: "none" }], { duration, easing });
  }
}

/** Espera a arte de um elemento abrir: ela já voa inteira. */
async function opened(element: HTMLElement): Promise<void> {
  const image = element instanceof HTMLImageElement ? element : element.querySelector("img");
  if (!image) return;
  const waited = new Promise<void>((done) => setTimeout(done, ART_WAIT_MS));
  await Promise.race([image.decode().catch(() => {}), waited]);
}

/**
 * Uma linha de lista anda até o lugar novo, só para cima ou para baixo (`animate:`). A largura dela pode mudar
 * junto, com a gaveta: acompanhar isso amassaria as letras.
 */
export function rearrange(_row: Element, { from, to }: { from: DOMRect; to: DOMRect }): AnimationConfig {
  const climb = from.top - to.top;
  if (climb === 0 || stillScreen()) return { duration: 0 };
  return { duration: 280, easing: cubicOut, css: (_arrived, left) => `transform: translateY(${left * climb}px)` };
}

/** Uma pergunta que sobe da borda de baixo, por cima do que está na tela, sem empurrar nada. */
export function sheet(_node: Element): TransitionConfig {
  return {
    duration: stillScreen() ? 0 : 260,
    easing: cubicOut,
    css: (_shown, hidden) => `transform: translateY(${hidden * 100}%)`,
  };
}

/** Bate na ponta e volta: o que se arrasta não vai além daquele lado. */
export function bump(element: HTMLElement, side: "left" | "right"): void {
  if (stillScreen()) return;
  const push = side === "left" ? "-6px" : "6px";
  element.animate([{ translate: "0" }, { translate: push }, { translate: "0" }], { duration: 220, easing: "ease-out" });
}

interface Fade {
  duration?: number;
  delay?: number;
}

/** Aparece e some no lugar. */
export function fade(_node: Element, { duration = 200, delay = 0 }: Fade = {}): TransitionConfig {
  if (stillScreen()) return { duration: 0 };
  return { duration, delay, css: (shown) => `opacity: ${shown}` };
}
