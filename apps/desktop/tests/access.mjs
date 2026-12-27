// The interface without a mouse and without eyes: the rules of WCAG 2.2 AA in every view, and the paths of the keyboard.
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { open, pages, project, start, withQuery } from "./browser.mjs";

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
    // Two exceptions of the rule that axe does not know: a word of a text is as wide as it is, and a line in the track is as wide as its
    // time, with the same line in the list beside it.
    const sizes = { "target-size": { enabled: !document.querySelector(".text-transcript button, .cb-track button") } };
    const runOnly = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"];
    const inner = ".example .cb-frame";
    if (!document.querySelector(inner)) return (await window.axe.run(document, { runOnly, rules: sizes })).violations;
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
  async "a project is created, renamed, moved to a folder and to the bin with the keyboard alone"() {
    const page = await open(browser, address, "/projects?theme=light");
    const type = async (text) => {
      await page.keyboard.press("ControlOrMeta+A");
      await page.keyboard.type(text);
    };
    await page.getByRole("button", { name: "Novo projeto" }).focus();
    await page.keyboard.press("Enter");
    await type("Filme novo");
    await page.keyboard.press("Enter");
    await page.getByRole("heading", { name: "Este projeto ainda não tem mídia" }).waitFor();
    await page.goBack();
    /** Opens the menu of the project and goes down to an action. */
    const act = async (name, action) => {
      const button = page.getByRole("button", { name: `Ações de ${name}` });
      await button.focus();
      await page.keyboard.press("Enter");
      for (let i = 0; i < 9; i += 1) {
        const on = await page.evaluate(() => document.activeElement?.textContent);
        if (on === action) return page.keyboard.press("Enter");
        await page.keyboard.press("ArrowDown");
      }
      throw new Error(`"${action}" was not reached`);
    };
    await act("Filme novo", "Renomear");
    await type("Filme pronto");
    await page.keyboard.press("Enter");
    await page.getByRole("link", { name: "Filme pronto" }).waitFor();
    await act("Filme pronto", "Mover para pasta");
    await page.getByRole("dialog").getByRole("combobox").selectOption({ label: "Pessoal" });
    await page.getByRole("dialog").getByRole("button", { name: "Mover para pasta" }).focus();
    await page.keyboard.press("Enter");
    await page.getByRole("link", { name: "Pessoal 1" }).waitFor();
    await act("Filme pronto", "Mover para a lixeira");
    await page.getByRole("link", { name: "Lixeira 2" }).waitFor();
    return (await page.getByRole("link", { name: "Filme pronto" }).count()) ? "it is still in the list" : null;
  },
  async "Escape closes the menu of a row and gives the focus back"() {
    const page = await open(browser, address, "/projects?theme=light");
    const button = page.getByRole("button", { name: "Ações de Podcast Margem" });
    await button.focus();
    await page.keyboard.press("Enter");
    if (
      !(await page
        .getByRole("menuitem")
        .first()
        .evaluate((e) => e === document.activeElement))
    )
      return "the first action has no focus";
    await page.keyboard.press("Escape");
    if (await page.getByRole("menu").count()) return "the menu stayed";
    return (await button.evaluate((e) => e === document.activeElement)) ? null : "the focus was lost";
  },
  async "a lost file says what to do"() {
    const page = await open(browser, address, `/project/${project}?theme=light`);
    await page.getByRole("button", { name: /^Reunião de pauta/ }).focus();
    await page.keyboard.press("Enter");
    await page.getByRole("dialog", { name: "Não encontramos “Reunião de pauta”" }).waitFor();
    await page.getByRole("button", { name: "Procurar arquivo" }).focus();
    await page.keyboard.press("Enter");
    await page.getByRole("dialog").waitFor({ state: "detached" });
    // The project is read again after the file is found.
    await page.getByText("Arquivo não encontrado").first().waitFor({ state: "detached", timeout: 3000 });
    return null;
  },
  async "files are chosen, one is left out, and the rest enters the project"() {
    const page = await open(browser, address, `/project/${project}/import?theme=light`);
    await page.getByRole("checkbox", { name: "Imagens drone.ts" }).focus();
    await page.keyboard.press("Space");
    if (!(await page.getByRole("checkbox", { name: "Depoimento_final.mov" }).isDisabled()))
      return "a damaged file enters";
    await page.getByRole("button", { name: "Importar 3 arquivos" }).focus();
    await page.keyboard.press("Enter");
    await page.getByText("12 mídias").waitFor();
    return null;
  },
  async "speech becomes text with the keyboard alone"() {
    const page = await open(browser, address, `/transcribe?project=${project}&theme=light`);
    await page.getByRole("checkbox", { name: "Entrevista 04, Tomás Reis" }).focus();
    await page.keyboard.press("Space");
    await page.getByRole("radio", { name: /large-v3-turbo, compact/ }).focus();
    await page.keyboard.press("ArrowLeft");
    if (!(await page.getByRole("radio", { name: /Whisper base/ }).isChecked())) return "the arrow chose no other model";
    await page.getByRole("button", { name: "Transcrever 7 arquivos" }).focus();
    await page.keyboard.press("Enter");
    await page.getByRole("heading", { name: "Tarefas" }).waitFor();
    return (await page.getByRole("heading", { name: "Agora" }).count()) ? null : "the queue is not there";
  },
  async "a project is dragged to a folder"() {
    const page = await open(browser, address, "/projects?theme=light");
    const from = await page.getByRole("link", { name: "Podcast Margem" }).boundingBox();
    const to = await page.getByRole("link", { name: /^Pessoal/ }).boundingBox();
    await page.mouse.move(from.x + 10, from.y + 8);
    await page.mouse.down();
    await page.mouse.move(to.x + 40, to.y + 12, { steps: 6 });
    await page.mouse.up();
    await page.getByRole("link", { name: "Pessoal 1" }).waitFor();
    return (await page.evaluate(() => location.hash)).startsWith("#/projects") ? null : "the drag opened the project";
  },
};

try {
  const routes = pages.flatMap((page) => variants.map((variant) => withQuery(page, variant)));
  // Some at a time: a page for each view at once is more than a small computer can draw.
  const left = [...routes];
  await Promise.all(
    Array.from({ length: 8 }, async () => {
      for (let next; (next = left.shift());) await rules(next);
    }),
  );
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
