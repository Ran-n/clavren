/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 11:29:44.685123
+ Revised: 	2026/12/28 14:23:41.699034
*/

// The licence texts a third-party package carries in its folder, and the one text file that lists
// every package and then each different text once, with the packages it covers. It names no folder
// of the build machine: the server embeds it.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

export type Package = { name: string; version: string; licence: string | null; home: string | null; texts: string[] };

const LICENCE_FILE = /^(licen[sc]es?|copying|copyright|notice|unlicense|third-party-licen[sc]es?)([-_.].*)?$/i;
const RULE = "=".repeat(80);

const readText = (file: string) => readFileSync(file, "utf8").replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n").trim();

/** The texts in `folder`'s licence files, and in every file of a licence folder such as LICENSES. */
export function licenceTexts(folder: string, names: RegExp = LICENCE_FILE): string[] {
  if (!existsSync(folder)) return [];
  const found = readdirSync(folder, { withFileTypes: true }).filter((entry) => names.test(entry.name));
  return found.flatMap((entry) => {
    const path = join(folder, entry.name);
    return entry.isDirectory() ? licenceTexts(path, /./) : [readText(path)];
  });
}

const title = (found: Package) => `${found.name} ${found.version}`;

function listed(packages: Package[]): string {
  return packages.map((found) => [title(found), found.licence, found.home].filter(Boolean).join(" — ")).join("\n");
}

/** Each different text once; copies that differ only in their line breaks count as the same. */
function grouped(packages: Package[]): string[] {
  const groups = new Map<string, { text: string; covers: string[] }>();
  for (const found of packages) {
    for (const text of found.texts) {
      const key = text.replace(/\s+/g, " ");
      const group = groups.get(key) ?? { text, covers: [] };
      if (!group.covers.includes(title(found))) group.covers.push(title(found));
      groups.set(key, group);
    }
  }
  return [...groups.values()].map(({ text, covers }) => `${RULE}\n${covers.join(", ")}\n${RULE}\n\n${text}\n`);
}

const byName = (a: Package, b: Package) => (title(a) < title(b) ? -1 : 1);

export function licencesFile(dashboard: Package[], server: Package[]): string {
  const [web, rust] = [[...dashboard].sort(byName), [...server].sort(byName)];
  return [
    "Third-party licences\n\nClavren includes the work of others, listed here with their licences. The licence texts follow the lists.",
    `In the dashboard and the public pages:\n\n${listed(web)}`,
    `In the server:\n\n${listed(rust)}\n`,
    ...grouped([...web, ...rust]),
  ].join("\n\n");
}
