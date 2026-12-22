// O movimento da janela principal diz onde cada coisa está. As seções ficam uma embaixo da outra,
// como no menu: descer nele traz a página de baixo. O detalhe de um jogo é uma gaveta à direita, e
// a capa do jogo voa da lista até ela. Com a gaveta já aberta, só o conteúdo dela se dissolve no do
// outro jogo. Cada tipo de mudança tem o próprio CSS em `motion.css` (`:active-view-transition-type`).
// Com o movimento reduzido no Windows, a mudança acontece de uma vez.
//
// Quem anda é medido junto com os outros, e só depois se move. Medir um, mover e medir o próximo faria o
// navegador refazer a página a cada um: com 300 jogos, a janela travaria por segundos.

import { flushSync } from "svelte";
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

/** Uma linha que ainda está abaixo da janela pode subir para ela com a mudança, e desliza junto com as outras. */
const JUST_BELOW = 120;

/**
 * Onde está cada coisa que anda de lado quando a página muda de largura (`data-glide`). O que não tem letras
 * para amassar também estica até a largura nova (`data-glide="stretch"`).
 */
function gliders(): Map<HTMLElement, DOMRect> {
  const places = new Map<HTMLElement, DOMRect>();
  for (const element of document.querySelectorAll<HTMLElement>("[data-glide]")) {
    const place = element.getBoundingClientRect();
    if (place.width > 0 && place.bottom > 0 && place.top < innerHeight + JUST_BELOW) places.set(element, place);
  }
  return places;
}

/** Cada uma parte de onde estava e desliza até o lugar novo, sem sumir no caminho e no ritmo da gaveta. */
function glide(before: Map<HTMLElement, DOMRect>): void {
  const pace = getComputedStyle(document.documentElement);
  const timing = {
    duration: parseFloat(pace.getPropertyValue("--glide")) * 1000,
    easing: pace.getPropertyValue("--ease-travel"),
  };
  const moves = Array.from(before, ([element, was]) => ({ element, was, now: element.getBoundingClientRect() }));
  for (const { element, was, now } of moves) {
    if (now.width === 0) continue;
    const moved = was.left - now.left;
    if (Math.abs(moved) >= 1) element.animate([{ translate: `${moved}px` }, { translate: "0" }], timing);
    if (element.dataset.glide === "stretch" && Math.abs(was.width - now.width) >= 1) {
      element.animate([{ width: `${was.width}px` }, { width: `${now.width}px` }], timing);
    }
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
 * Uma lista que vai mudar de ordem ou de tamanho. Chamado depois da mudança, o que volta daqui leva cada linha
 * de onde ela estava até o lugar novo. Só as que se veem andam.
 */
export function rearrange(list: HTMLElement): () => void {
  const before = placesIn(list);
  return () => {
    if (stillScreen()) return;
    const seen = ({ top, height }: RowPlace) => top + height > 0 && top < list.clientHeight;
    const moves = Array.from(placesIn(list), ([row, now]) => ({ row, was: before.get(row), now }));
    for (const { row, was, now } of moves) {
      if (!was || was.top === now.top || !(seen(was) || seen(now))) continue;
      const path = [{ transform: `translateY(${was.top - now.top}px)` }, { transform: "none" }];
      // Somado ao movimento que ainda não acabou: outra mudança no meio do caminho não dá um salto.
      row.animate(path, { duration: 280, easing: "cubic-bezier(0.33, 1, 0.68, 1)", composite: "add" });
    }
  };
}

interface RowPlace {
  top: number;
  height: number;
}

/** Onde cada linha fica na parte da lista que se vê, sem contar o movimento dela. */
function placesIn(list: HTMLElement): Map<Element, RowPlace> {
  const start = list.offsetTop + list.scrollTop;
  const rows = [...list.children].filter((row) => row instanceof HTMLElement);
  return new Map(rows.map((row) => [row, { top: row.offsetTop - start, height: row.offsetHeight }]));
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

/** O que acabou de ser medido sobe até o lugar dele. */
export function rise(_node: Element): TransitionConfig {
  if (stillScreen()) return { duration: 0 };
  return {
    duration: 420,
    easing: cubicOut,
    css: (shown, hidden) => `opacity: ${shown}; transform: translateY(${hidden * 10}px)`,
  };
}

/** Uma barra cresce da esquerda até o tamanho dela. */
export function grow(_bar: Element): TransitionConfig {
  if (stillScreen()) return { duration: 0 };
  return { duration: 600, easing: cubicOut, css: (grown) => `transform: scaleX(${grown}); transform-origin: left` };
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
