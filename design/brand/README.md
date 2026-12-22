# Marca

O símbolo do Stapes é o estribo, o menor osso do corpo. Dentro do ouvido, um músculo preso a ele o segura quando um som é alto demais. O app faz o mesmo com um jogo.

| Arquivo | Para quê |
| --- | --- |
| `stapes-app-icon` | O ícone do app: o símbolo em grafite sobre o amarelo |
| `stapes-mark-protecting` | O símbolo protegendo, com a base em amarelo |
| `stapes-mark-on-graphite` | O símbolo sobre fundo escuro |
| `stapes-mark-on-bone` | O símbolo sobre fundo claro |
| `stapes-mark-muff` | O símbolo todo em amarelo |
| `stapes-mark-transparent` | O símbolo em grafite, sem fundo |

As fontes são os SVG de [`svg`](svg). Os PNG, de 1024 × 1024, saem deles:

```powershell
npx @tauri-apps/cli@2 icon design/brand/svg/<nome>.svg -o <pasta> -p 1024
```

A imagem que aparece quando alguém manda o link do repositório é `stapes-link.png`, de 1280 × 640. Ela sai de [`link.html`](link.html), com o `npm ci` já feito:

```powershell
& "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe" --headless=new --hide-scrollbars --allow-file-access-from-files --window-size=1280,640 --screenshot="$PWD\design\brand\stapes-link.png" "$PWD\design\brand\link.html"
```

O GitHub só a aceita à mão, em **Settings > General > Social preview**.

## Cores

| | Escuro | Claro | Uso |
| --- | --- | --- | --- |
| Fundo | `#131517` | `#E6E6E1` | As janelas |
| Texto | `#ECE7DD` | `#15171A` | O que se lê, e o som que se ouve |
| Amarelo | `#F5C02E` | `#F2B917` | Só o que o Stapes faz: proteger, baixar, medir |

Todas as cores, medidas e tempos estão em [`packages/design-tokens`](../../packages/design-tokens). As letras são Archivo e IBM Plex Mono.
