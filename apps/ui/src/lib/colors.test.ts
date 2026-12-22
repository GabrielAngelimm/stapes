import { describe, expect, it } from "vitest";
import tokens from "../../../../packages/design-tokens/src/tokens.json";

/** O contraste que a WCAG 2.2 pede: para ler um texto, e para distinguir um controle. */
const TO_READ = 4.5;
const TO_SEE = 3;

/** O que vai sobre o quê nas telas, como o `usage` de cada cor promete. */
const PAIRS: [front: string, contrast: number, behind: string[]][] = [
  ["ink", TO_READ, ["ground", "surface", "surface-raised", "control", "control-hover", "control-track", "control-on", "muff-wash"]],
  ["ink-muted", TO_READ, ["ground", "surface", "surface-raised", "control", "control-hover", "control-track"]],
  ["ink-soft", TO_READ, ["surface-raised", "control-on", "muff-wash"]],
  ["muff-ink", TO_READ, ["ground", "surface", "surface-raised"]],
  ["on-muff", TO_READ, ["muff"]],
  ["line-strong", TO_SEE, ["surface", "surface-raised"]],
  ["focus", TO_SEE, ["ground", "surface", "surface-raised", "control"]],
];

describe.each(["dark", "light"] as const)("as cores do tema %s", (theme) => {
  const color = (name: string) => {
    const token = tokens.color.tokens.find((token) => token.name === name);
    if (!token) throw new Error(`Não existe a cor ${name}.`);
    return token.value[theme];
  };

  it.each(PAIRS)("%s tem contraste de pelo menos %s com o que fica atrás", (front, contrast, behind) => {
    const weak = behind.filter((name) => contrastBetween(color(front), color(name)) < contrast);
    expect(weak).toEqual([]);
  });
});

function contrastBetween(one: string, other: string): number {
  const [darker = 0, lighter = 0] = [luminance(one), luminance(other)].sort((a, b) => a - b);
  return (lighter + 0.05) / (darker + 0.05);
}

/** A luminância relativa de uma cor `#rrggbb`, pela WCAG. */
function luminance(hex: string): number {
  const linear = (at: number) => {
    const part = Number.parseInt(hex.slice(at, at + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * linear(1) + 0.7152 * linear(3) + 0.0722 * linear(5);
}
