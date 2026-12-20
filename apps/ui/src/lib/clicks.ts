// O segundo clique de um clique duplo cai no que o primeiro acabou de abrir, e confirmaria uma pergunta que
// ninguém leu. Ele só vale se ainda for na mesma tecla.

/** O que se clica inteiro: o desenho e o texto de uma tecla são a própria tecla. */
const CONTROLS = "button, label, summary, [role]";

/** Diz se um clique sobrou de um clique duplo que começou em outra coisa. `count` é a conta do navegador. */
export function strayClicks(): (count: number, on: unknown) => boolean {
  let first: unknown;
  return (count, on) => {
    if (count > 1) return on !== first;
    first = on;
    return false;
  };
}

/** Ignora esses cliques na janela inteira. */
export function ignoreStrayClicks(): void {
  const isStray = strayClicks();
  const listener = (event: MouseEvent) => {
    const on = event.target instanceof Element ? event.target.closest(CONTROLS) : null;
    if (!isStray(event.detail, on)) return;
    event.preventDefault();
    event.stopImmediatePropagation();
  };
  addEventListener("click", listener, { capture: true });
}
