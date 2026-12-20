// O tema da interface: o do Windows, Noite ou Dia. É uma preferência só da tela (`memory.ts`).

import { THEME, recall, remember } from "./memory";
import { moveTo } from "./motion";
import { paintWindow } from "./native";

export type Theme = "system" | "dark" | "light";

export function readTheme(): Theme {
  const stored = recall(THEME);
  return stored === "dark" || stored === "light" ? stored : "system";
}

/** `system` deixa os tokens seguirem o Windows; os outros fixam o tema. */
function applyTheme(theme: Theme): void {
  const { dataset } = document.documentElement;
  if (theme === "system") delete dataset.theme;
  else dataset.theme = theme;
  paintWindow();
}

/** Troca o tema: as cores antigas somem por cima das novas. */
export function saveTheme(theme: Theme): void {
  void moveTo(["dissolve"], () => applyTheme(theme));
  remember(THEME, theme);
}

/** Aplica o tema salvo e acompanha as mudanças: as de outra janela do Stapes e as do Windows. */
export function followTheme(): void {
  applyTheme(readTheme());
  addEventListener("storage", ({ key }) => {
    if (key === THEME) applyTheme(readTheme());
  });
  matchMedia("(prefers-color-scheme: light)").addEventListener("change", paintWindow);
}
