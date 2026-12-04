// Gera dist/tokens.css e dist/tokens.ts a partir de src/tokens.json.
//
// src/tokens.json é a mesma fonte do design system publicado: quando um token
// muda lá, ele é copiado para cá e este script regenera o CSS usado pelo app.
// Sem dependências: roda com o Node puro.

import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const tokens = JSON.parse(await readFile(join(root, "src", "tokens.json"), "utf8"));

const [primary, ...others] = tokens.color.themes.map((theme) => theme.id);
if (primary !== "dark" || others.length !== 1) {
  throw new Error(`Esperava os temas [dark, light], recebi [${[primary, ...others].join(", ")}]`);
}
const secondary = others[0];

const valueFor = (token, theme) =>
  typeof token.value === "string" ? token.value : (token.value[theme] ?? token.value[primary]);

const colorAndShadowLines = (theme) =>
  [...tokens.color.tokens, ...(tokens.shadow?.tokens ?? [])].map(
    (token) => `  --${token.name}: ${valueFor(token, theme)};`,
  );

const scaleLines = ["spacing", "radius"].flatMap((family) =>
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

// Escuro primeiro: o Stapes vive ao lado de jogos. O claro segue o Windows ou a escolha do usuário.
// `data-theme` vale em qualquer elemento, para a amostra de um tema aparecer dentro do outro.
const css = [
  "/* Gerado por scripts/build.mjs a partir de src/tokens.json. Não edite à mão. */",
  block(`:root, [data-theme="${primary}"]`, [...colorAndShadowLines(primary), "  color-scheme: dark;", ...scaleLines, ...fontLines]),
  `@media (prefers-color-scheme: light) {\n${block(
    `  :root:not([data-theme="${primary}"])`,
    [...colorAndShadowLines(secondary).map((line) => `  ${line}`), "    color-scheme: light;"],
  )}\n}`,
  block(`[data-theme="${secondary}"]`, [...colorAndShadowLines(secondary), "  color-scheme: light;"]),
  ...typeClasses,
  "",
].join("\n\n");

const names = (family) => (tokens[family]?.tokens ?? []).map((token) => JSON.stringify(token.name));
const ts = `// Gerado por scripts/build.mjs a partir de src/tokens.json. Não edite à mão.

export type ColorToken = ${names("color").join(" | ")};
export type SpaceToken = ${names("spacing").join(" | ")};
export type RadiusToken = ${names("radius").join(" | ")};

/** Referência CSS de um token: \`cssVar("muff")\` → \`var(--muff)\`. */
export const cssVar = (token: ColorToken | SpaceToken | RadiusToken): string => \`var(--\${token})\`;
`;

const dist = join(root, "dist");
await mkdir(dist, { recursive: true });
await writeFile(join(dist, "tokens.css"), css);
await writeFile(join(dist, "tokens.ts"), ts);
console.log(`tokens: ${tokens.color.tokens.length} cores, ${typeClasses.length} estilos de texto → dist/`);
