// O que só interessa à tela fica no navegador, e não no motor: o tema e a apresentação já vista.
// Todas as janelas do Stapes compartilham o mesmo armazenamento. Sem ele, nada se lembra e nada quebra.

const THEME = "stapes.theme";
const WELCOME = "stapes.welcome";

export type Memory = typeof THEME | typeof WELCOME;
export { THEME, WELCOME };

export function recall(key: Memory): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

export function remember(key: Memory, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    // A escolha vale só até esta janela fechar.
  }
}
