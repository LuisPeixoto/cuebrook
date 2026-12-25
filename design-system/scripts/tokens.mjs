// Writes src/tokens.css from tokens.json and refuses pairs of colours with little contrast.
// `--check` fails when the file on disk is stale.
import { readFileSync, writeFileSync } from "node:fs";

const root = new URL("..", import.meta.url);
const t = JSON.parse(readFileSync(new URL("tokens.json", root), "utf8"));
const themes = t.color.themes.map((x) => x.id);
const [first] = themes;
const raw = (tok, th) => (typeof tok.value === "string" ? tok.value : (tok.value[th] ?? tok.value[first]));
const css = (v) => v.replace(/^\{(.+)\}$/, "var(--$1)");

const face = t.type.fonts.map(
  (f) => `@font-face {
  font-family: "${f.family}";
  src: url("../${f.file}") format("woff2");
  font-weight: ${f.weight};
  font-display: swap;
  unicode-range: ${f.unicodeRange};
}`,
);
const themed = (th) =>
  [...t.color.tokens, ...t.shadow.tokens]
    .filter((tok) => th === first || typeof tok.value !== "string")
    .map((tok) => `  --${tok.name}: ${css(raw(tok, th))};`)
    .join("\n");
const fixed = [...t.spacing.tokens, ...t.radius.tokens]
  .map((x) => `  --${x.name}: ${x.value};`)
  .concat(Object.entries(t.type.families).map(([k, v]) => `  --font-${k}: ${v};`))
  .join("\n");
const styles = t.type.groups.flatMap((g) =>
  g.styles.map(
    (s) => `.${s.name} {
  font: ${s.fontWeight} ${s.fontSize}/${s.lineHeight} var(--font-${s.family ?? g.family});
  letter-spacing: ${s.letterSpacing};
}`,
  ),
);
const sheet = [
  "/* Written from tokens.json by scripts/tokens.mjs. Do not edit by hand. */",
  ...face,
  `:root,\n[data-theme="${first}"] {\n  color-scheme: light;\n${themed(first)}\n}`,
  ...themes.slice(1).map((th) => `[data-theme="${th}"] {\n  color-scheme: dark;\n${themed(th)}\n}`),
  `:root {\n${fixed}\n}`,
  ...styles,
  "",
].join("\n\n");
const target = new URL("src/tokens.css", root);
if (process.argv.includes("--check")) {
  if (readFileSync(target, "utf8").replace(/\r\n/g, "\n") !== sheet) {
    console.error("src/tokens.css is stale: run npm run tokens");
    process.exit(1);
  }
} else writeFileSync(target, sheet);

const byName = Object.fromEntries(t.color.tokens.map((x) => [x.name, x]));
const hex = (n, th) => {
  const v = raw(byName[n], th);
  const a = v.match(/^\{(.+)\}$/);
  return a ? hex(a[1], th) : v;
};
const lum = (h) =>
  [1, 3, 5]
    .map((i) => parseInt(h.slice(i, i + 2), 16) / 255)
    .map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
    .reduce((s, c, i) => s + c * [0.2126, 0.7152, 0.0722][i], 0);
const ratio = (a, b) => {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};
const grounds = ["bg", "surface", "surface-sunken", "surface-selected"];
const speakers = [1, 2, 3, 4, 5, 6].map((n) => `speaker-${n}`);
const pairs = [
  ...["text", "text-soft", "accent", "positive", "warning", "negative", "info", ...speakers].flatMap((f) =>
    grounds.map((b) => [f, b, 4.5]),
  ),
  ["on-accent", "accent", 4.5],
  ["on-accent", "accent-hover", 4.5],
  ["surface", "text", 4.5],
  ["text", "mark", 4.5],
  ["brand-ink", "brand-signal", 4.5],
  ...["focus", "line-control"].flatMap((f) => grounds.map((b) => [f, b, 3])),
];
const bad = themes
  .flatMap((th) => pairs.map(([f, b, min]) => ({ th, f, b, min, r: ratio(hex(f, th), hex(b, th)) })))
  .filter((p) => p.r < p.min);
if (bad.length) {
  for (const p of bad) console.error(`Low contrast in ${p.th}: ${p.f} on ${p.b} = ${p.r.toFixed(2)} (needs ${p.min})`);
  process.exit(1);
}
console.log(`tokens: ${pairs.length * themes.length} contrast pairs approved`);
