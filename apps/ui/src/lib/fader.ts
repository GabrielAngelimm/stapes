// Um fader na mão do jogador: arrastar a capa, com o mouse, a caneta ou o dedo, e andar com o teclado.

import type { Step } from "./levels";

/** O que acontece enquanto a capa está na mão. O trilho vai de 0 a 1 e, puxando além das pontas, passa disso. */
export interface Pull {
  onmove: (at: number) => void;
  ondrop: (at: number) => void;
  /** Algo tirou a capa da mão no meio do caminho: nada deve mudar. */
  oncancel: () => void;
}

const PRIMARY_BUTTON = 0;

/** Deixa arrastar a partir de qualquer ponto do trilho (`use:pull`). */
export function pull(rail: HTMLElement, { onmove, ondrop, oncancel }: Pull): { destroy: () => void } {
  /** O ponteiro que segura a capa. Um segundo dedo não a disputa. */
  let holder: number | null = null;
  const at = ({ clientX }: PointerEvent) => {
    const { left, width } = rail.getBoundingClientRect();
    return (clientX - left) / width;
  };
  function letGo(): boolean {
    const wasHeld = holder !== null;
    holder = null;
    return wasHeld;
  }
  function cancel() {
    if (letGo()) oncancel();
  }

  const gone = new AbortController();
  const listen = <Type extends keyof HTMLElementEventMap>(
    type: Type,
    listener: (event: HTMLElementEventMap[Type]) => void,
  ) => rail.addEventListener(type, listener, { signal: gone.signal });

  listen("pointerdown", (event) => {
    if (event.button !== PRIMARY_BUTTON || holder !== null) return;
    holder = event.pointerId;
    rail.setPointerCapture(holder);
    onmove(at(event));
  });
  listen("pointermove", (event) => {
    if (event.pointerId === holder) onmove(at(event));
  });
  listen("pointerup", (event) => {
    if (event.pointerId === holder && letGo()) ondrop(at(event));
  });
  // Ao soltar, isto também chega, e aí não há mais nada na mão.
  listen("lostpointercapture", cancel);
  // Esc desiste só do arrasto: o que está em volta, e também fecha com Esc, não chega a saber.
  const desist = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || holder === null) return;
    event.stopPropagation();
    rail.releasePointerCapture(holder);
    cancel();
  };
  window.addEventListener("keydown", desist, { capture: true, signal: gone.signal });
  // O foco vai para a capa, para acertar com as setas depois de soltar.
  listen("mousedown", (event) => {
    event.preventDefault();
    rail.querySelector<HTMLElement>('[role="slider"]')?.focus({ preventScroll: true });
  });

  return {
    destroy() {
      gone.abort();
      cancel();
    },
  };
}

const KEYS: Record<string, Step> = {
  ArrowRight: { way: "higher", stride: "fine" },
  ArrowUp: { way: "higher", stride: "fine" },
  ArrowLeft: { way: "lower", stride: "fine" },
  ArrowDown: { way: "lower", stride: "fine" },
  PageUp: { way: "higher", stride: "wide" },
  PageDown: { way: "lower", stride: "wide" },
  End: { way: "higher", stride: "end" },
  Home: { way: "lower", stride: "end" },
};

/** Para onde uma tecla leva um fader, como em qualquer controle deslizante. As outras não mexem nele. */
export function stepOfKey(key: string): Step | null {
  return KEYS[key] ?? null;
}
