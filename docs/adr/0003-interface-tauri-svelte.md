# 0003. Construir a interface com Tauri 2 e Svelte 5

- Situação: Aceita
- Data: 2026-11-29

## Contexto

A interface é o diferencial do Stapes. Ela precisa ficar igual ao design system, que já existe em HTML e CSS, com animações, um medidor ao vivo e os temas claro e escuro.

## Decisão

Tauri 2, que usa a WebView2 do próprio Windows, com Svelte 5, TypeScript estrito e Vite. O CSS vem de `packages/design-tokens` e `packages/ui-kit`.

## Alternativas

- **Electron.** Leva um Chromium inteiro, de 150 a 300 MB.
- **React.** Tem um ecossistema maior, mas pesa mais e pede cuidado para redesenhar um medidor 15 vezes por segundo. O Svelte vira atualizações diretas na página.
- **Slint ou WinUI 3.** Ver [0001](0001-dois-processos.md).

## Consequências

- O Windows 11 já vem com a WebView2, então o instalador fica pequeno. Onde ela falta, o instalador a instala.
- O que foi desenhado é o que vai para a tela.
- O medidor é só CSS, e quase não usa o processador.
