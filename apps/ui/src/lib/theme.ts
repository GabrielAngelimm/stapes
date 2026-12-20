// O tema da interface: o do Windows, Noite ou Dia. É uma preferência só da tela (`memory.ts`).

import { THEME, recall, remember } from "./memory";
import { moveTo } from "./motion";

export type Theme = "system" | "dark" | "light";

export function readTheme(): Theme {
  const stored = recall(THEME);
  return stored === "dark" || stored === "light" ? stored : "system";
}

/** `system` deixa os tokens seguirem `prefers-color-scheme`; os outros fixam o tema. */
export function applyTheme(theme: Theme): void {
  if (theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
}

/** Troca o tema: as cores antigas somem por cima das novas. */
export function saveTheme(theme: Theme): void {
  moveTo(["theme"], () => applyTheme(theme));
  remember(THEME, theme);
}

/** Aplica o tema salvo e acompanha mudanças feitas em outra janela do Stapes. */
export function followTheme(): void {
  applyTheme(readTheme());
  window.addEventListener("storage", (event) => {
    if (event.key === THEME) applyTheme(readTheme());
  });
}

