// Checks the reference: every screen of design/screens.json has its page and its picture, nothing else is there, every link
// between pages works, and nothing is loaded from the internet.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const folder = join(root, "design/screens");
const errors = [];
const screens = JSON.parse(readFileSync(join(root, "design/screens.json"), "utf8"));
// The gallery is drawn by the kit itself, so it has a picture and no page.
const expected = new Set(
  screens.flatMap((s) => [
    `${s.id}.webp`,
    ...(s.id === "component-gallery" ? [] : [`${s.id}.html`]),
    ...(s.dark ? [`${s.id}-dark.webp`, `${s.id}-dark.html`] : []),
  ]),
);
const found = readdirSync(folder).filter((name) => !name.startsWith("."));
for (const name of expected) if (!found.includes(name)) errors.push(`design/screens/${name} is missing`);
for (const name of found)
  if (!expected.has(name)) errors.push(`design/screens/${name} is in no screen of screens.json`);
for (const name of found.filter((n) => n.endsWith(".html"))) {
  const page = readFileSync(join(folder, name), "utf8");
  for (const [, target] of page.matchAll(/(?:href|src)="([^"#]+)/g)) {
    if (/^https?:/.test(target)) errors.push(`${name} loads ${target}`);
    else if (!existsSync(resolve(folder, target))) errors.push(`${name}: ${target} does not exist`);
  }
}
if (errors.length) {
  console.error(errors.join("\n"));
  process.exit(1);
}
console.log(`design: ${screens.length} screens, ${found.length} files, every link works`);
