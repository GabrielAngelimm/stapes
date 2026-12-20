// O tema da interface: o do Windows, Noite ou Dia. É uma preferência só da tela, então fica
// no navegador (todas as janelas do Stapes compartilham o mesmo armazenamento) e não no motor.

import { moveTo, spreadFrom } from "./motion";

export type Theme = "system" | "dark" | "light";

const KEY = "stapes.theme";

export function readTheme(): Theme {
  try {
    const stored = localStorage.getItem(KEY);
    return stored === "dark" || stored === "light" ? stored : "system";
  } catch {
    return "system";
  }
}

/** `system` deixa os tokens seguirem `prefers-color-scheme`; os outros fixam o tema. */
export function applyTheme(theme: Theme): void {
  if (theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
}

/** Troca o tema a partir do botão escolhido: as cores novas se espalham dele até cobrir a janela. */
export function saveTheme(theme: Theme, from: Element): void {
  spreadFrom(from);
  moveTo(["theme"], () => applyTheme(theme));
  try {
    localStorage.setItem(KEY, theme);
  } catch {
    // Sem armazenamento, o tema vale só para esta janela até ela fechar.
  }
}

/** Aplica o tema salvo e acompanha mudanças feitas em outra janela do Stapes. */
export function followTheme(): void {
  applyTheme(readTheme());
  window.addEventListener("storage", (event) => {
    if (event.key === KEY) applyTheme(readTheme());
  });
}

