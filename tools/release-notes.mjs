// O texto da release no GitHub. É a parte de uma versão no CHANGELOG.md, e depois como instalar.
//
//   node tools/release-notes.mjs <versão> <arquivo de saída>

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";

const [version, output] = process.argv.slice(2);
if (!output) throw new Error("Uso: node tools/release-notes.mjs <versão> <arquivo de saída>");

const changelog = readFileSync(new URL("../CHANGELOG.md", import.meta.url), "utf8").replaceAll("\r\n", "\n");
const section = changelog.split(/^## /m).find((part) => part.startsWith(`[${version}]`));
if (!section) throw new Error(`O CHANGELOG.md não tem a parte da versão ${version}.`);

const install = `## Instalar

Baixe o \`Stapes-${version}-setup.exe\`, logo abaixo, e abra. Ele roda no Windows 11 e não pede administrador.

O instalador ainda não tem assinatura digital, então o Windows pode avisar que não conhece o programa. Se isso acontecer, \
clique em **Mais informações** e em **Executar assim mesmo**. O \`SHA256SUMS.txt\` serve para conferir o arquivo.`;

mkdirSync(dirname(output), { recursive: true });
writeFileSync(output, `${section.slice(section.indexOf("\n")).trim()}\n\n${install}\n`);
