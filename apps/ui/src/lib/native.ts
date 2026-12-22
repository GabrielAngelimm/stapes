// Tudo o que as telas pedem ao Windows passa por aqui. No navegador, durante o desenvolvimento, não há janela
// nenhuma, e cada pedido não faz nada.

import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow, type WebviewWindow } from "@tauri-apps/api/webviewWindow";

import type { GameKey } from "./protocol";

/** A página está numa janela do Stapes, e não no navegador. */
export const isNative = isTauri();

/** As janelas do Stapes, com os nomes de `tauri.conf.json`. */
export type WindowName = "flyout" | "notice" | "main";

/** Qual delas é esta. No navegador, `#notice` e `#main` abrem as outras. */
export function windowName(): WindowName {
  const name = isNative ? getCurrentWebviewWindow().label : location.hash.slice(1);
  return name === "notice" || name === "main" ? name : "flyout";
}

/** Um pedido só falha com a janela já fechando, e aí não faz mais falta. */
function ask(request: (window: WebviewWindow) => Promise<unknown>): void {
  if (!isNative) return;
  request(getCurrentWebviewWindow()).catch((error: unknown) => console.warn("Stapes: a janela não atendeu", error));
}

/**
 * Mostra a janela acima do relógio, com a altura do conteúdo até onde a tela deixa, e a acompanha enquanto ele
 * muda (`{@attach}`).
 */
export function fitWindow(content: HTMLElement): () => void {
  let height = 0;
  function fit(): void {
    const natural = Math.ceil(content.getBoundingClientRect().height);
    if (natural === height) return;
    height = natural;
    ask(() => invoke("place_window", { height }));
  }
  // A primeira vez não espera pelo observador: escondida, a janela não desenha nada, e ele não diria nada.
  fit();
  const resize = new ResizeObserver(fit);
  resize.observe(content);
  return () => resize.disconnect();
}

/** Um lugar da janela principal aonde o painel leva: um jogo, aberto na biblioteca, ou o volume do jogador. */
export type Place = { type: "game"; game: GameKey } | { type: "volume" };

/** Abre a janela principal, ou a traz para a frente, no lugar pedido. */
export const openMain = (place?: Place) => ask(() => invoke("open_main", { place }));

/** Abre no navegador a página onde se conta um problema. */
export const reportProblem = () => ask(() => invoke("report_problem"));

export const showWindow = () => ask((window) => window.show().then(() => window.setFocus()));
export const hideWindow = () => ask(() => invoke("hide_window"));
export const minimizeWindow = () => ask((window) => window.minimize());
export const toggleMaximizeWindow = () => ask((window) => window.toggleMaximize());
export const closeWindow = () => ask((window) => window.close());

/** O fundo de cada janela. */
const GROUNDS: Record<WindowName, string> = {
  flyout: "var(--surface)",
  notice: "var(--surface)",
  main: "var(--ground)",
};

/**
 * Pinta a janela da cor do tema: é ela que aparece onde a página ainda não chegou, ao redimensionar. Num tema de
 * contraste, a cor é uma das do Windows, e só o navegador sabe quanto ela tem de vermelho, verde e azul.
 */
export function paintWindow(): void {
  ask((window) => {
    const sample = document.body.appendChild(document.createElement("i"));
    sample.style.color = GROUNDS[windowName()];
    const [red = 0, green = 0, blue = 0] = getComputedStyle(sample).color.match(/\d+/g)?.map(Number) ?? [];
    sample.remove();
    return window.setBackgroundColor([red, green, blue]);
  });
}

/** Ouve a janela até a função devolvida ser chamada. */
function follow(listen: (window: WebviewWindow) => Promise<UnlistenFn>): () => void {
  if (!isNative) return () => {};
  const listening = listen(getCurrentWebviewWindow());
  return () => void listening.then((stop) => stop());
}

/** Diz aonde o painel pediu que esta janela vá. Com `opening`, ela está nascendo por causa do pedido. */
export const onPlaceAsked = (callback: (place: Place, opening: boolean) => void) =>
  follow(async (window) => {
    const take = (opening: boolean) =>
      ask(async () => {
        const place = await invoke<Place | null>("take_asked_place");
        if (place) callback(place, opening);
      });
    const stop = await window.listen("place-asked", () => take(false));
    take(true);
    return stop;
  });

export const onFocusLost = (callback: () => void) =>
  follow((window) => window.onFocusChanged(({ payload: focused }) => focused || callback()));

/** Responde agora e a cada mudança de tamanho da janela, o que inclui minimizar e maximizar. */
function onResized(answer: (window: WebviewWindow) => Promise<void>): () => void {
  ask(answer);
  return follow((window) => window.onResized(() => ask(answer)));
}
/** Diz se a janela está maximizada, agora e quando isso muda. */
export const onMaximized = (callback: (maximized: boolean) => void) =>
  onResized((window) => window.isMaximized().then(callback));
/** Diz se a janela está minimizada, agora e quando isso muda. */
export const onMinimized = (callback: (minimized: boolean) => void) =>
  onResized((window) => window.isMinimized().then(callback));

/** O endereço de uma imagem deste PC. No navegador, os caminhos já são da web. */
export const fileUrl = (path: string) => (isNative ? convertFileSrc(path) : path);

/** As teclas com que um navegador busca, recarrega, imprime, salva ou mostra o código da página. */
const BROWSER_KEYS = new Set(["f3", "f5", "f7"]);
const BROWSER_COMMANDS = new Set(["f", "g", "j", "p", "r", "s", "u"]);

/** Desliga o que um navegador faz e um app não: estas teclas e o menu do botão direito, fora dos campos de texto. */
export function leaveBrowserOut(): void {
  addEventListener("contextmenu", (event) => {
    if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
  });
  addEventListener("keydown", (event) => {
    const key = event.key.toLowerCase();
    if (BROWSER_KEYS.has(key) || (event.ctrlKey && BROWSER_COMMANDS.has(key))) event.preventDefault();
  });
}
