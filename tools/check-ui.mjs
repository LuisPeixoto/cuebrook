// Rejects, in the interface: a visual value that is not a token, a sentence outside the catalogues, and a component of the kit
// without an example in the gallery.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseAst } from "rolldown/parseAst";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const errors = [];
const walk = (folder) =>
  readdirSync(folder).flatMap((name) => {
    const path = join(folder, name);
    return statSync(path).isDirectory() ? walk(path) : [path];
  });
const files = [...walk(join(root, "apps/desktop/src")), ...walk(join(root, "design-system/src"))]
  .map((path) => relative(root, path).replaceAll("\\", "/"))
  .filter((file) => !/\.test\.tsx?$/.test(file) && file !== "design-system/src/tokens.css");
const read = (file) => readFileSync(join(root, file), "utf8").replace(/\r\n/g, "\n");
const lineAt = (text, index) => text.slice(0, index).split("\n").length;

const colour = /#[0-9a-f]{3,8}\b|\b(rgb|hsl|oklch|lab)a?\(/i;
const spoken = new Set(["aria-label", "title", "placeholder", "alt", "label", "hint", "description", "aria-valuetext"]);
const letters = /\p{L}{2,}/u;
// The name of the product is the same in every language.
const names = new Set(["Cuebrook", "github.com/LuisPeixoto/cuebrook"]);

function checkStyles(file, text) {
  const body = text.replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, " "));
  for (const match of body.matchAll(/(?<![\w-])([a-z-]+)\s*:\s*([^;{}]+)(?=[;}])/g)) {
    const [, property, value] = match;
    const at = `${file}:${lineAt(body, match.index)}`;
    if (colour.test(value)) errors.push(`${at}: colour "${value.trim()}" is not a token`);
    if (
      file.startsWith("apps/") &&
      /^(font|font-size|letter-spacing|border-radius|line-height)$/.test(property) &&
      /\d(px|em|rem|pt)\b/.test(value)
    ) {
      errors.push(`${at}: ${property}: ${value.trim()} is not a token`);
    }
    if (
      file.startsWith("apps/") &&
      /^(gap|padding|margin)(-|$)/.test(property) &&
      /(?<![\w.-])([2-9]|\d{2,})(px|em|rem|pt)\b/.test(value)
    ) {
      errors.push(`${at}: ${property}: ${value.trim()} is not a token`);
    }
  }
}

function checkCode(file, text) {
  const say = (node, what) => errors.push(`${file}:${lineAt(text, node.start)}: ${what}`);
  const sentence = (node, value) => {
    if (letters.test(value) && !names.has(value.trim())) say(node, `"${value.trim()}" belongs in the catalogue`);
  };
  const plain = (node) => {
    if (!node) return;
    if (node.type === "Literal" && typeof node.value === "string") sentence(node, node.value);
    if (node.type === "TemplateLiteral") for (const part of node.quasis) sentence(node, part.value.cooked ?? "");
    if (node.type === "ConditionalExpression") [node.consequent, node.alternate].forEach(plain);
    if (node.type === "LogicalExpression") plain(node.right);
  };
  const visit = (node, parent) => {
    if (!node || typeof node !== "object") return;
    if (Array.isArray(node)) return node.forEach((child) => visit(child, parent));
    if (node.type === "JSXText") sentence(node, node.value);
    if (node.type === "JSXExpressionContainer" && parent?.type !== "JSXAttribute") plain(node.expression);
    if (node.type === "JSXAttribute" && spoken.has(node.name.name))
      plain(node.value?.type === "JSXExpressionContainer" ? node.value.expression : node.value);
    if (node.type === "Literal" && typeof node.value === "string" && colour.test(node.value))
      say(node, `colour "${node.value}" is not a token`);
    for (const [key, child] of Object.entries(node))
      if (key !== "type" && typeof child === "object") visit(child, node);
  };
  visit(parseAst(text, { lang: file.endsWith("x") ? "tsx" : "ts" }).body, null);
}

for (const file of files) {
  const text = read(file);
  if (file.endsWith(".css")) checkStyles(file, text);
  // The checks position a frame by hand; nobody sees it.
  else if (/\.tsx?$/.test(file) && !/messages\.|self-check|restart-check|measure/.test(file)) checkCode(file, text);
}

const shown = new Set(
  [...read("design-system/gallery/examples.tsx").matchAll(/^\s*e\(\s*"(\w+)"/gm)].map(([, name]) => name),
);
for (const file of files.filter((f) => /^design-system\/src\/\w+\.tsx$/.test(f))) {
  for (const [, name] of read(file).matchAll(/^export function ([A-Z]\w+)/gm)) {
    if (!shown.has(name) && name !== "UiTextProvider") errors.push(`${file}: ${name} has no example in the gallery`);
  }
}
if (errors.length) {
  console.error(errors.join("\n"));
  process.exit(1);
}
console.log(`ui: ${files.length} files use only tokens and catalogues, ${shown.size} components have an example`);
