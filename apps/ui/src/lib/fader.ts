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

/** A mão que segura a capa. Um segundo dedo não a disputa. */
interface Hand {
  pointer: number;
  /** Onde ela apertou. */
  pressedAt: number;
  /** A que distância do meio da capa ela a pegou: a capa anda junto, sem pular para debaixo dela. */
  grip: number;
  /** A capa já saiu do lugar. Só segurá-la não muda nada. */
  moved: boolean;
}

/** Deixa arrastar a partir de qualquer ponto do trilho (`use:pull`). Fora da capa, ela vai até o ponto apertado. */
export function pull(rail: HTMLElement, { onmove, ondrop, oncancel }: Pull): { destroy: () => void } {
  let hand: Hand | null = null;
  const findCap = () => rail.querySelector<HTMLElement>('[role="slider"]');
  /** A que distância do meio da capa a mão apertou, ou `null` fora dela. */
  function gripOf({ target, clientX }: PointerEvent): number | null {
    const cap = findCap();
    if (!cap?.contains(target as Node)) return null;
    const { left, width } = cap.getBoundingClientRect();
    return clientX - left - width / 2;
  }
  /** Onde o meio da capa fica no trilho, com a mão neste ponto. */
  function placeOf({ clientX }: PointerEvent, grip: number): number {
    const { left, width } = rail.getBoundingClientRect();
    return (clientX - grip - left) / width;
  }
  function cancel() {
    if (!hand) return;
    hand = null;
    oncancel();
  }

  const gone = new AbortController();
  const listen = <Type extends keyof HTMLElementEventMap>(
    type: Type,
    listener: (event: HTMLElementEventMap[Type]) => void,
  ) => rail.addEventListener(type, listener, { signal: gone.signal });

  listen("pointerdown", (event) => {
    if (event.button !== PRIMARY_BUTTON || hand) return;
    const grip = gripOf(event);
    hand = { pointer: event.pointerId, pressedAt: event.clientX, grip: grip ?? 0, moved: grip === null };
    rail.setPointerCapture(event.pointerId);
    if (hand.moved) onmove(placeOf(event, hand.grip));
  });
  listen("pointermove", (event) => {
    if (event.pointerId !== hand?.pointer) return;
    hand.moved ||= event.clientX !== hand.pressedAt;
    if (hand.moved) onmove(placeOf(event, hand.grip));
  });
  listen("pointerup", (event) => {
    if (event.pointerId !== hand?.pointer) return;
    const { grip, moved } = hand;
    hand = null;
    if (moved) ondrop(placeOf(event, grip));
    else oncancel();
  });
  // Ao soltar, isto também chega, e aí não há mais nada na mão.
  listen("lostpointercapture", cancel);
  // Esc desiste só do arrasto: o que está em volta, e também fecha com Esc, não chega a saber.
  const desist = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || !hand) return;
    event.stopPropagation();
    rail.releasePointerCapture(hand.pointer);
    cancel();
  };
  window.addEventListener("keydown", desist, { capture: true, signal: gone.signal });
  // O foco vai para a capa, para acertar com as setas depois de soltar.
  listen("mousedown", (event) => {
    event.preventDefault();
    findCap()?.focus({ preventScroll: true });
  });

  return {
    destroy() {
      gone.abort();
      cancel();
    },
  };
}

/** Um botão que mexeu num fader e vai sumir passa o foco para a capa dele, no mesmo quadro (`<section>`). */
export function focusCap(button: Element): void {
  button.closest("section")?.querySelector<HTMLElement>('[role="slider"]')?.focus({ preventScroll: true });
}

/** O que o teclado faz com a capa. */
export interface Walk {
  /** Um passo. `held`: a tecla está segurada, e a capa ainda não parou. */
  onstep: (step: Step, held: boolean) => void;
  /** A tecla que ele segurava foi solta: vale onde a capa parou. */
  onsettle: () => void;
}

/** As teclas de um controle deslizante (`use:walk`, na capa). */
export function walk(cap: HTMLElement, { onstep, onsettle }: Walk): void {
  let held = false;
  const settle = () => {
    if (held) onsettle();
    held = false;
  };
  cap.addEventListener("keydown", (event) => {
    const step = KEYS[event.key];
    if (!step) return;
    event.preventDefault();
    held ||= event.repeat;
    onstep(step, event.repeat);
  });
  cap.addEventListener("keyup", settle);
  cap.addEventListener("blur", settle);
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
