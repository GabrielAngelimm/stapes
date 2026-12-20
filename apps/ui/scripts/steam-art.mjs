// As capas da biblioteca de exemplo (`src/dev`): as que a Steam já guardou neste PC. O repositório não leva
// a arte de nenhum jogo. Sem a Steam, ou sem o jogo na conta, aparecem as iniciais dele.

import { createReadStream } from "node:fs";
import { readdir, stat } from "node:fs/promises";
import { join } from "node:path";

/** Onde a Steam está. Se não for no lugar de sempre, `STEAM_PATH` diz onde. */
const STEAM = process.env.STEAM_PATH ?? "C:/Program Files (x86)/Steam";

/** O nome de cada imagem nas versões antigas e nas novas da Steam, como em `artwork.rs` do motor. */
const FILES = {
  cover: ["library_600x900.jpg", "library_capsule.jpg"],
  banner: ["header.jpg", "library_header.jpg"],
  hero: ["library_hero.jpg"],
};

/** A imagem mais recente de um jogo: na pasta dele ou numa subpasta, uma para cada imagem. */
async function find(appId, kind) {
  const folder = join(STEAM, "appcache/librarycache", appId);
  const inside = await readdir(folder, { withFileTypes: true }).catch(() => []);
  const folders = [folder, ...inside.filter((entry) => entry.isDirectory()).map((entry) => join(folder, entry.name))];
  for (const name of FILES[kind]) {
    const paths = folders.map((each) => join(each, name));
    const found = await Promise.all(
      paths.map(async (path) => ({ path, modified: (await stat(path).catch(() => null))?.mtimeMs ?? 0 })),
    );
    const newest = found.sort((a, b) => b.modified - a.modified)[0];
    if (newest?.modified) return newest.path;
  }
  return null;
}

/** O plugin do Vite que responde a `/steam/<appid>/<cover|banner|hero>.jpg`, só em desenvolvimento. */
export function steamArt() {
  return {
    name: "stapes:steam-art",
    apply: "serve",
    configureServer({ middlewares }) {
      middlewares.use("/steam", async (request, response) => {
        const [, appId, kind] = /^\/(\d+)\/(cover|banner|hero)\.jpg$/.exec(request.url) ?? [];
        const path = appId && (await find(appId, kind));
        if (!path) {
          response.writeHead(404).end();
          return;
        }
        response.writeHead(200, { "Content-Type": "image/jpeg" });
        createReadStream(path).pipe(response);
      });
    },
  };
}
