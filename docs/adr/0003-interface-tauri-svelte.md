# 0003. Construir a interface com Tauri 2 e Svelte 5

- Status: Aceito
- Data: 2026-11-29

## Contexto

O diferencial do Stapes é a interface: ela precisa ficar igual ao design system, com animações de mola, medidor ao vivo e temas claro e escuro. O design system já existe em HTML e CSS.

## Decisão

Tauri 2 (WebView2 do próprio Windows) com Svelte 5, TypeScript estrito e Vite. O CSS vem de `packages/design-tokens` e `packages/ui-kit`, gerados do mesmo design system.

## Alternativas consideradas

- **Electron**: traz um Chromium inteiro, de 150 a 300 MB por instância.
- **React**: ecossistema maior, mas runtime mais pesado e re-renderização que exige cuidado para um medidor a 15 quadros por segundo. Svelte compila para atualizações diretas no DOM.
- **Slint / WinUI 3**: ver ADR 0001.

## Consequências

- O WebView2 já vem no Windows 11, então o instalador fica pequeno.
- O que foi desenhado é o que vai para a tela, sem tradução.
- O medidor usa CSS (variáveis e máscara) em vez de canvas: quase nenhum custo de CPU.
