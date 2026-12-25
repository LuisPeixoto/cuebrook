// The interface without a mouse and without eyes: the rules of WCAG 2.2 AA in every view, and the paths of the keyboard.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { open, sections, start } from "./browser.mjs";

const axe = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");
const { browser, address, stop } = await start();
let failed = 0;
const fail = (text) => ((failed += 1), console.log(`FAIL ${text}`));

const variants = ["theme=light", "theme=dark", "theme=light&contrast=high", "theme=dark&contrast=high&language=en"];
async function rules(route) {
  const page = await open(browser, address, route);
  await page.addScriptTag({ content: axe });
  // The gallery shows the whole frame of a screen inside a screen. Only there, a second set of landmarks is expected.
  const violations = await page.evaluate(async () => {
    for (const details of document.querySelectorAll("details")) details.open = true;
    const runOnly = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"];
    const inner = ".example .cb-frame";
    if (!document.querySelector(inner)) return (await window.axe.run(document, { runOnly })).violations;
    // This rule counts what was left out too, so the frame of the app is counted by hand.
    const one = { rules: { "landmark-no-duplicate-main": { enabled: false } } };
    const found = (await window.axe.run({ exclude: [[inner]] }, { runOnly, ...one })).violations;
    const mains = [...document.querySelectorAll("main")].filter((main) => !main.closest(".example")).length;
    if (mains !== 1) found.push({ id: "main", help: `the app has ${mains} main landmarks`, nodes: [] });
    const rules = Object.fromEntries(
      ["landmark-main-is-top-level", "landmark-no-duplicate-main", "landmark-unique"].map((id) => [
        id,
        { enabled: false },
      ]),
    );
    return [...found, ...(await window.axe.run({ include: [[inner]] }, { runOnly, rules })).violations];
  });
  await page.context().close();
  for (const v of violations) {
    const where = v.nodes.slice(0, 4).map((n) => `\n     ${n.target.join(" ")}: ${n.any[0]?.message ?? n.html}`);
    fail(`${route}: ${v.id}, ${v.help} (${v.nodes.length})${where.join("")}`);
  }
}

const components = "/settings/components?theme=light";
const general = "/settings/general";
const root = (page, name) => page.evaluate((key) => document.documentElement.dataset[key], name);
const paths = {
  async "the arrows change the theme and Space turns a switch on"() {
    const page = await open(browser, address, general);
    await page.getByRole("radio", { name: "Claro" }).focus();
    await page.keyboard.press("Space");
    await page.keyboard.press("ArrowRight");
    if ((await root(page, "theme")) !== "dark") return "the arrow did not choose the dark theme";
    await page.getByRole("switch", { name: "Alto contraste" }).focus();
    await page.keyboard.press("Space");
    return (await root(page, "contrast")) === "high" ? null : "the switch did not turn on";
  },
  async "Tab reaches every control of every component, and each one shows the focus"() {
    const page = await open(browser, address, components);
    const wanted = await page.evaluate(() => {
      const list = [
        ...document.querySelectorAll("a[href], button, input, select, textarea, summary, [tabindex='0']"),
      ].filter((e) => !e.disabled && e.tabIndex >= 0 && e.getClientRects().length);
      const groups = new Set();
      // Tab stops once in a group of radio buttons.
      return list.filter((e) => e.type !== "radio" || (!groups.has(e.name) && groups.add(e.name))).length;
    });
    const seen = await page.evaluateHandle(() => new Set());
    for (let i = 0; i < wanted + 40; i += 1) {
      await page.keyboard.press("Tab");
      const state = await page.evaluate((all) => {
        const e = document.activeElement;
        if (!e || e === document.body) return "left";
        if (all.has(e)) return "again";
        all.add(e);
        const marked = [e, e.nextElementSibling, e.closest("label")].some((part) => {
          const style = part && getComputedStyle(part);
          return style && style.outlineStyle !== "none" && parseFloat(style.outlineWidth) >= 2;
        });
        return marked ? "ok" : e.outerHTML.slice(0, 120);
      }, seen);
      if (state === "left" || state === "again") break;
      if (state !== "ok") return `no focus shown on ${state}`;
    }
    const reached = await seen.evaluate((all) => all.size);
    return reached >= wanted ? null : `it reached ${reached} of ${wanted}`;
  },
  async "a dialog keeps the focus inside, closes with Escape and gives the focus back"() {
    const page = await open(browser, address, components);
    const button = page.getByRole("button", { name: "Abrir exemplo" });
    await button.focus();
    await page.keyboard.press("Enter");
    if (!(await page.getByRole("dialog").isVisible())) return "it did not open";
    for (let i = 0; i < 6; i += 1) {
      await page.keyboard.press("Tab");
      const out = await page.evaluate(
        () => document.activeElement !== document.body && !document.activeElement?.closest("dialog"),
      );
      if (out) return "the focus left the dialog";
    }
    await page.keyboard.press("Escape");
    if (await page.getByRole("dialog").count()) return "Escape did not close it";
    return (await button.evaluate((e) => e === document.activeElement)) ? null : "the focus was lost";
  },
  async "a menu moves with the arrows and goes around"() {
    const page = await open(browser, address, components);
    const items = page.getByRole("menuitem");
    await items.first().focus();
    await page.keyboard.press("ArrowUp");
    if (!(await items.last().evaluate((e) => e === document.activeElement))) return "it did not go to the last";
    await page.keyboard.press("ArrowDown");
    return (await items.first().evaluate((e) => e === document.activeElement)) ? null : "it did not go around";
  },
  async "a table sorts and says how"() {
    const page = await open(browser, address, components);
    const table = page.getByRole("table");
    await table.getByRole("button", { name: "Tamanho" }).focus();
    await page.keyboard.press("Enter");
    const order = () => table.locator("th[aria-sort]").getAttribute("aria-sort");
    if ((await order()) !== "ascending") return "the header does not say the order";
    if (!(await table.locator("tbody tr").first().textContent())?.includes("NLLB")) return "the rows did not move";
    await page.keyboard.press("Enter");
    return (await order()) === "descending" ? null : "it did not turn the order around";
  },
  async "the divider, the waveform and the slider answer to the arrows"() {
    const page = await open(browser, address, components);
    for (const [what, part] of [
      ["divider", page.getByRole("separator").first()],
      ["waveform", page.getByRole("slider", { name: "Áudio da Entrevista 04" })],
      ["slider", page.getByRole("slider", { name: "Caracteres por segundo" })],
    ]) {
      const value = () => part.evaluate((e) => e.value ?? e.getAttribute("aria-valuenow"));
      const before = await value();
      await part.focus();
      await page.keyboard.press("ArrowRight");
      if ((await value()) === before) return `the ${what} did not move`;
    }
    return null;
  },
};

try {
  const routes = sections.flatMap((section) => variants.map((variant) => `/settings/${section}?${variant}`));
  await Promise.all(routes.map(rules));
  await Promise.all(
    Object.entries(paths).map(async ([name, run]) => {
      const problem = await run().catch((error) => error.message.split("\n")[0]);
      if (problem) fail(`${name}: ${problem}`);
      else console.log(`ok   ${name}`);
    }),
  );
  console.log(
    `access: ${routes.length} views by the rules, ${Object.keys(paths).length} keyboard paths, ${failed} faults`,
  );
} finally {
  await stop();
}
process.exit(failed ? 1 : 0);
