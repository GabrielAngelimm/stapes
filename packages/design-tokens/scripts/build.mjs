// Gera dist/tokens.css a partir de src/tokens.json, a única fonte de cores, tipos, espaços, raios e curvas.
// Sem dependências: roda com o Node puro.

import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const tokens = JSON.parse(await readFile(join(root, "src", "tokens.json"), "utf8"));

const THEMES = ["dark", "light", "contrast"];
const themes = tokens.color.themes.map((theme) => theme.id);
if (themes.join() !== THEMES.join()) throw new Error(`Esperava os temas [${THEMES}], recebi [${themes}]`);

/** As cores e as sombras de um tema. Toda cor existe nos três. */
const colorAndShadowLines = (theme) =>
  [...tokens.color.tokens, ...tokens.shadow.tokens].map(({ name, value }) => {
    if (!value[theme]) throw new Error(`Falta a cor "${name}" no tema "${theme}"`);
    return `  --${name}: ${value[theme]};`;
  });

const scaleLines = ["spacing", "radius", "ease"].flatMap((family) =>
  tokens[family].tokens.map((token) => `  --${token.name}: ${token.value};`),
);

const fontLines = Object.entries(tokens.type.families).map(
  ([key, stack]) => `  --font-${key}: ${stack};`,
);

const typeClasses = tokens.type.groups.flatMap((group) =>
  group.styles.map((style) => {
    const family = style.family ?? group.family;
    const declarations = [
      `font-family: var(--font-${family})`,
      `font-size: ${style.fontSize}`,
      `line-height: ${style.lineHeight}`,
      `font-weight: ${style.fontWeight}`,
      style.letterSpacing ? `letter-spacing: ${style.letterSpacing}` : null,
    ].filter(Boolean);
    return `.${style.name} { ${declarations.join("; ")}; }`;
  }),
);

const block = (selector, lines) => `${selector} {\n${lines.join("\n")}\n}`;
const media = (query, rule) => `@media (${query}) {\n${rule.replace(/^/gm, "  ")}\n}`;

// Escuro primeiro: o Stapes vive ao lado de jogos. O claro segue o Windows ou a escolha do jogador.
// `data-theme` vale em qualquer elemento, para a amostra de um tema aparecer dentro do outro.
// No alto contraste, o Windows apagaria fundos e relevos, e com eles os medidores e as teclas. Como toda cor do app
// já é uma do sistema, ele pode deixar o desenho como está.
const css = [
  "/* Gerado por scripts/build.mjs a partir de src/tokens.json. Não edite à mão. */",
  block(':root, [data-theme="dark"]', [...colorAndShadowLines("dark"), "  color-scheme: dark;", ...scaleLines, ...fontLines]),
  media(
    "prefers-color-scheme: light",
    block(':root:not([data-theme="dark"])', [...colorAndShadowLines("light"), "  color-scheme: light;"]),
  ),
  block('[data-theme="light"]', [...colorAndShadowLines("light"), "  color-scheme: light;"]),
  media(
    "forced-colors: active",
    block(":root:root, [data-theme][data-theme]", [...colorAndShadowLines("contrast"), "  forced-color-adjust: none;"]),
  ),
  ...typeClasses,
  "",
].join("\n\n");

const dist = join(root, "dist");
await mkdir(dist, { recursive: true });
await writeFile(join(dist, "tokens.css"), css);
console.log(`tokens: ${tokens.color.tokens.length} cores, ${typeClasses.length} estilos de texto → dist/tokens.css`);
