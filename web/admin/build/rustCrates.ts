/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 11:29:44.904633
+ Revised: 	2026/12/28 14:23:41.771498
*/

// The Rust crates linked into the server binary, with their licence texts, as cargo knows them:
// `cargo tree` says which ones (no build, test or macro crates), `cargo metadata` where each one's
// files are. Always `--locked`: building the dashboard must never change Cargo.lock.

import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { licenceTexts, type Package } from "./licenceTexts.ts";

/** Where the releases run: a few crates differ from one system to another. */
const RELEASE_TARGET = "aarch64-unknown-linux-gnu";
const MAX_OUTPUT_BYTES = 256 * 1024 * 1024;

type CargoPackage = { name: string; version: string; license: string | null; repository: string | null; source: string | null; manifest_path: string };

function run(program: "cargo" | "rustc", repository: string, args: string[]): string {
  try {
    return execFileSync(program, args, { cwd: repository, encoding: "utf8", maxBuffer: MAX_OUTPUT_BYTES, stdio: ["ignore", "pipe", "pipe"] });
  } catch (failure) {
    const details = (failure as { stderr?: string }).stderr?.trim() || String(failure);
    throw new Error(`the third-party licences need ${program} (and a Cargo.lock that is up to date): ${details}`, { cause: failure });
  }
}

/** `name version` of every crate in the binary. */
function linkedCrates(repository: string): Set<string> {
  const args = ["tree", "--locked", "--package", "clavren-server", "--edges", "normal,no-proc-macro", "--target", RELEASE_TARGET, "--prefix", "none", "--format", "{p}"];
  const lines = run("cargo", repository, args).split("\n");
  return new Set(lines.flatMap((line) => /^(\S+) v(\S+)/.exec(line)?.slice(1, 3).join(" ") ?? []));
}

/** The standard library, which every Rust binary holds and cargo doesn't list. */
function standardLibrary(repository: string): Package {
  const version = /^rustc (\S+)/.exec(run("rustc", repository, ["--version"]))?.[1] ?? "";
  const licences = join(run("rustc", repository, ["--print", "sysroot"]).trim(), "share/doc/rust/licenses");
  const texts = licenceTexts(licences, /^(Apache-2\.0|MIT)\.txt$/);
  return { name: "Rust standard library", version, licence: "MIT OR Apache-2.0", home: "https://github.com/rust-lang/rust", texts };
}

export function rustCrates(repository: string): Package[] {
  const linked = linkedCrates(repository);
  const metadata = JSON.parse(run("cargo", repository, ["metadata", "--locked", "--format-version", "1"])) as { packages: CargoPackage[] };
  const crates = metadata.packages
    // a package without a source is Clavren's own
    .filter((found) => found.source !== null && linked.has(`${found.name} ${found.version}`))
    .map((found) => ({ name: found.name, version: found.version, licence: found.license, home: found.repository, texts: licenceTexts(dirname(found.manifest_path)) }));
  return [standardLibrary(repository), ...crates];
}
