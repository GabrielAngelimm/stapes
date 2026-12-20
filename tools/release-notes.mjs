// Tira do CHANGELOG.md a parte de uma versão: é o texto da release no GitHub.
//
//   node tools/release-notes.mjs <versão> <arquivo de saída>

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";

const [version, output] = process.argv.slice(2);
if (!output) throw new Error("Uso: node tools/release-notes.mjs <versão> <arquivo de saída>");

const changelog = readFileSync(new URL("../CHANGELOG.md", import.meta.url), "utf8").replaceAll("\r\n", "\n");
const section = changelog.split(/^## /m).find((part) => part.startsWith(`[${version}]`));
if (!section) throw new Error(`O CHANGELOG.md não tem a parte da versão ${version}.`);

mkdirSync(dirname(output), { recursive: true });
writeFileSync(output, `${section.slice(section.indexOf("\n")).trim()}\n`);
