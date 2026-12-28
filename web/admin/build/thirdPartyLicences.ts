/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 11:29:45.092313
+ Revised: 	2026/12/28 14:23:41.815363
*/

// Vite plugin: writes dist/third-party-licences.txt, which About links to and the server embeds
// with the rest of dist. It covers the npm packages whose code is in the bundle and the Rust crates
// in the server binary. A build that can't list them fails, rather than ship the file incomplete.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Plugin } from "vite";
import { licencesFile, licenceTexts, type Package } from "./licenceTexts.ts";
import { rustCrates } from "./rustCrates.ts";

export const LICENCES_FILE = "third-party-licences.txt";

type NpmPackage = { name: string; version: string; license?: string; homepage?: string };

/** The folder of the npm package a bundled module belongs to; none for the project's own. */
function packageFolder(module: string, nodeModules: string): string | null {
  // the build tools add small helpers of their own, under names such as "\0vite/preload-helper.js"
  const helper = /^\0(vite|rolldown)\//.exec(module)?.[1];
  if (helper) return join(nodeModules, helper);
  return /^\0?(.*\/node_modules\/(?:@[^/]+\/)?[^/]+)\//.exec(module.replaceAll("\\", "/"))?.[1] ?? null;
}

/** Where Vite's own licence ends and those of its other parts, none of them in the bundle, begin. */
const NOT_BUNDLED = "\n# Licenses of bundled dependencies";

function npmPackage(folder: string): Package {
  const { name, version, license, homepage } = JSON.parse(readFileSync(join(folder, "package.json"), "utf8")) as NpmPackage;
  const texts = licenceTexts(folder, /^licen[sc]e([-_.].*)?$/i).map((text) => (text.split(NOT_BUNDLED)[0] ?? "").trim());
  return { name, version, licence: license ?? null, home: homepage ?? null, texts };
}

export function thirdPartyLicences(admin: string): Plugin {
  return {
    name: "third-party-licences",
    configureServer(server) {
      server.middlewares.use(`/${LICENCES_FILE}`, (_request, response) => {
        response.setHeader("Content-Type", "text/plain; charset=utf-8");
        response.end("Third-party licences are listed when the dashboard is built (npm run build).\n");
      });
    },
    generateBundle(_options, bundle) {
      const modules = Object.values(bundle).flatMap((output) => (output.type === "chunk" ? Object.keys(output.modules) : []));
      const folders = new Set(modules.flatMap((module) => packageFolder(module, join(admin, "node_modules")) ?? []));
      const [dashboard, server] = [[...folders].map(npmPackage), rustCrates(join(admin, "../.."))];
      for (const found of [...dashboard, ...server]) {
        if (found.texts.length === 0) this.error(`${found.name} ${found.version} carries no licence text: add it by hand in web/admin/build`);
      }
      this.emitFile({ type: "asset", fileName: LICENCES_FILE, source: licencesFile(dashboard, server) });
    },
  };
}
