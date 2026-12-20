// Junta, num arquivo só, a licença de tudo o que vai dentro dos programas do Stapes.
//
//   node tools/licenses.mjs <arquivo de saída>
//
// Do lado do Rust, quem diz o que entra em cada programa é o próprio cargo. Do lado da interface, são os poucos
// pacotes de BUNDLED. Licenças com o mesmo texto aparecem uma vez, com a lista de quem as usa.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = dirname(dirname(fileURLToPath(import.meta.url)));
const PROGRAMS = ["stapes-engine", "stapes-ui"];
const TARGET = "x86_64-pc-windows-msvc";
// O que o Vite põe no pacote da interface. As outras dependências só trabalham na compilação.
const BUNDLED = ["@fontsource-variable/archivo", "@fontsource/ibm-plex-mono", "@tauri-apps/api", "clsx", "svelte"];

const LICENSE_FILE = /^(licen[cs]e|copying|unlicense|notice)/i;
const LINE = "=".repeat(100);

/** Roda um programa na raiz do repositório e devolve o que ele escreveu. */
function run(program, ...args) {
  return execFileSync(program, args, { cwd: ROOT, encoding: "utf8", maxBuffer: 256 * 1024 * 1024 }).trim();
}

/** Os textos de licença que um pacote traz. De quem deixa escolher a licença, fica só a MIT. */
function licenseTexts(folder, license) {
  const files = readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && LICENSE_FILE.test(entry.name))
    .map((entry) => entry.name);
  const mit = files.filter((name) => /mit/i.test(name));
  const chosen = /\bOR\b|\//.test(license) && mit.length > 0 ? mit : files;
  return chosen.map((name) => readFileSync(join(folder, name), "utf8").replaceAll("\r\n", "\n").trim());
}

/** O texto para um pacote que não traz a licença junto. */
function pointer(authors) {
  const by = authors.length > 0 ? `\nAutores: ${authors.join(", ")}` : "";
  return `O pacote não traz o texto da licença, que está em https://spdx.org/licenses/${by}`;
}

/** Cada biblioteca do Rust que entra nos programas, sem as que só trabalham na compilação. */
function crates() {
  const metadata = JSON.parse(
    run("cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET),
  );
  const packages = new Map(metadata.packages.map((item) => [item.id, item]));
  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
  const isMacro = (item) => item.targets.some((target) => target.kind.includes("proc-macro"));

  const inside = new Set();
  const pending = metadata.packages.filter((item) => PROGRAMS.includes(item.name)).map((item) => item.id);
  while (pending.length > 0) {
    const id = pending.pop();
    if (inside.has(id) || isMacro(packages.get(id))) continue;
    inside.add(id);
    const normal = nodes.get(id).deps.filter((dep) => dep.dep_kinds.some((kind) => kind.kind === null));
    pending.push(...normal.map((dep) => dep.pkg));
  }

  return [...inside]
    .map((id) => packages.get(id))
    .filter((item) => item.source !== null)
    .map((item) => ({
      title: `${item.name} ${item.version} (${item.license}) https://crates.io/crates/${item.name}/${item.version}`,
      texts: licenseTexts(dirname(item.manifest_path), item.license),
      fallback: pointer(item.authors),
    }));
}

/** A biblioteca padrão do Rust, que também entra em todo programa. */
function rustLibrary() {
  const version = run("rustc", "--version").split(" ")[1];
  const file = join(run("rustc", "--print", "sysroot"), "share/doc/rust/licenses/MIT.txt");
  return {
    title: `Rust ${version}, biblioteca padrão (MIT OR Apache-2.0) https://github.com/rust-lang/rust`,
    texts: existsSync(file) ? [readFileSync(file, "utf8").trim()] : [],
    fallback: pointer(["The Rust Project Contributors"]),
  };
}

/** Os pacotes do npm que a interface leva. */
function npmPackages() {
  return BUNDLED.map((name) => {
    const folder = join(ROOT, "node_modules", name);
    const { version, license } = JSON.parse(readFileSync(join(folder, "package.json"), "utf8"));
    return {
      title: `${name} ${version} (${license}) https://www.npmjs.com/package/${name}`,
      texts: licenseTexts(folder, license),
      fallback: pointer([]),
    };
  });
}

const [output] = process.argv.slice(2);
if (!output) throw new Error("Uso: node tools/licenses.mjs <arquivo de saída>");

const everything = [...npmPackages(), rustLibrary(), ...crates()];
const users = new Map();
for (const { title, texts, fallback } of everything) {
  for (const text of texts.length > 0 ? texts : [fallback]) {
    users.set(text, [...(users.get(text) ?? []), title]);
  }
}

const sections = [...users]
  .map(([text, titles]) => ({ text, titles: titles.sort() }))
  .sort((a, b) => (a.titles[0] < b.titles[0] ? -1 : 1))
  .map(({ text, titles }) => `${LINE}\n${titles.join("\n")}\n\n${text}\n`);

const introduction = `O Stapes usa, sem alterações, as bibliotecas e as fontes abaixo. O endereço de cada uma leva ao código-fonte dela.
`;
mkdirSync(dirname(output), { recursive: true });
writeFileSync(output, [introduction, ...sections].join("\n"));
console.log(`${everything.length} licenças de terceiros em ${output}`);
