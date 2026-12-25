// Checks that every link inside the Markdown files points to a file and a heading that exist.
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const skip = new Set(["node_modules", "target", "dist", ".git", ".local"]);
const walk = (folder) =>
  readdirSync(folder).flatMap((name) => {
    if (skip.has(name)) return [];
    const path = join(folder, name);
    return statSync(path).isDirectory() ? walk(path) : name.endsWith(".md") ? [path] : [];
  });
const text = (path) => readFileSync(path, "utf8").replace(/\r\n/g, "\n");
const anchors = (path) =>
  new Set(
    [
      ...text(path)
        .replace(/```[\s\S]*?```/g, "")
        .matchAll(/^#{1,6} (.+)$/gm),
    ].map(([, title]) =>
      title
        .toLowerCase()
        .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
        .replace(/[^\p{L}\p{N} _-]/gu, "")
        .replace(/ /g, "-"),
    ),
  );

const errors = [];
const files = walk(root);
for (const file of files) {
  const body = text(file)
    .replace(/```[\s\S]*?```/g, "")
    .replace(/`[^`\n]*`/g, "");
  for (const [, target] of body.matchAll(/\]\(([^)\s]+)\)/g)) {
    if (/^(https?|mailto):/.test(target)) continue;
    const [path, anchor] = target.split("#");
    const full = path ? resolve(dirname(file), decodeURIComponent(path)) : file;
    if (!existsSync(full)) errors.push(`${relative(root, file)}: ${target} does not exist`);
    else if (anchor && full.endsWith(".md") && !anchors(full).has(anchor))
      errors.push(`${relative(root, file)}: ${target} has no such heading`);
  }
}
if (errors.length) {
  console.error(errors.join("\n"));
  process.exit(1);
}
console.log(`docs: ${files.length} files, every link works`);
