// Gathers the licence of everything that ships inside the app, from the packages themselves, into one text that goes with it.
// Usage: node tools/build-notices.mjs   (after cargo and npm brought the packages)
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const out = join(root, "apps/desktop/src-tauri/binaries/THIRD-PARTY.txt");
const run = (...args) => execFileSync("cargo", args, { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 });

/** Only what is inside the programs: nothing that is used to test or to build them. */
const used = new Set();
for (const name of ["cuebrook-desktop", "cuebrook-cli"])
  for (const line of run(
    "tree",
    "--locked",
    "-p",
    name,
    "-e",
    "normal",
    "--target",
    "all",
    "--prefix",
    "none",
    "-f",
    "{p}",
  ).split("\n")) {
    const [, crate, version] = /^(\S+) v(\S+)/.exec(line) ?? [];
    if (crate) used.add(`${crate} ${version}`);
  }
const metadata = JSON.parse(run("metadata", "--locked", "--format-version", "1"));
const isText = (name) =>
  /^(licen[cs]e|copying|notice|copyright|unlicense)/i.test(name) && !/\.(rs|toml|html|json)$/i.test(name);
const read = (folder) =>
  readdirSync(folder, { withFileTypes: true })
    .filter((one) => one.isFile() && isText(one.name))
    .map((one) => ({
      name: one.name,
      text: readFileSync(join(folder, one.name), "utf8").replace(/\r\n/g, "\n").trim(),
    }))
    .filter((one) => one.text.length > 40);

const packages = metadata.packages
  .filter((one) => one.source && used.has(`${one.name} ${one.version}`))
  .map((one) => ({
    name: `${one.name} ${one.version}`,
    licence: one.license ?? "see the text",
    place: one.repository ?? "",
    authors: one.authors,
    files: read(dirname(one.manifest_path)),
  }));
// The packages of the interface that go to the window, and what they bring.
const seen = new Set();
const visit = (name, from) => {
  const folder = [join(from, "node_modules", name), join(root, "node_modules", name)].find((path) =>
    existsSync(join(path, "package.json")),
  );
  if (!folder || seen.has(folder)) return;
  seen.add(folder);
  const one = JSON.parse(readFileSync(join(folder, "package.json"), "utf8"));
  if (!one.name.startsWith("@cuebrook/"))
    packages.push({
      name: `${one.name} ${one.version}`,
      licence: one.license,
      place: one.homepage ?? "",
      authors: [],
      files: read(folder),
    });
  for (const next of Object.keys(one.dependencies ?? {})) visit(next, folder);
};
const desktop = join(root, "apps/desktop");
for (const name of Object.keys(JSON.parse(readFileSync(join(desktop, "package.json"), "utf8")).dependencies ?? {}))
  visit(name, desktop);

/** Some packages only say the name of their licence. Its text is the same one of another package that has it. */
const starts = {
  "MPL-2.0": /^\s*Mozilla Public License Version 2\.0/i,
  "Apache-2.0": /^\s*Apache License\s+Version 2\.0/i,
  "BSD-3-Clause": /Neither the name/i,
};
const known = {};
for (const [id, start] of Object.entries(starts))
  known[id] = packages
    .flatMap((one) => one.files)
    .find((file) => start.test(file.text) && file.text.length > 1000)?.text;
const mit = (authors) =>
  `Copyright (c) ${authors.length ? authors.map((one) => one.replace(/\s*<[^>]*>/, "")).join(", ") : "the authors of the package"}

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;
const missing = [];
for (const one of packages) {
  if (one.files.length) continue;
  const id = ["MIT", "Apache-2.0", "MPL-2.0", "BSD-3-Clause"].find((name) => one.licence?.includes(name));
  const text = id === "MIT" ? mit(one.authors) : known[id];
  if (text) one.files = [{ name: id, text }];
  else missing.push(`${one.name}: ${one.licence}`);
}
if (missing.length) {
  console.error(`No text for:\n${missing.join("\n")}`);
  process.exit(1);
}
// The same text is written once, with everyone that uses it.
const texts = new Map();
for (const one of packages)
  for (const file of one.files) {
    const key = file.text.replace(/\s+/g, " ");
    if (!texts.has(key)) texts.set(key, { text: file.text, names: new Set() });
    texts.get(key).names.add(one.name);
  }
packages.sort((a, b) => a.name.localeCompare(b.name));
const rule = "=".repeat(80);
const all = [
  `Cuebrook is made with the work of ${packages.length} packages. Their licences are below, each text once, with the packages that use it.`,
  packages.map((one) => `${one.name}  ${one.licence}  ${one.place}`.trim()).join("\n"),
  ...[...texts.values()].map(({ text, names }) => `${rule}\n${[...names].sort().join(", ")}\n${rule}\n\n${text}`),
].join("\n\n");
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, `${all}\n`);
console.log(`${packages.length} packages, ${texts.size} texts, ${(all.length / 1e6).toFixed(1)} MB`);
