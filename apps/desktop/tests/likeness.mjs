// The kit beside the approved screens: the same part is measured in both, in both themes, and each value must be the same.
// A difference is accepted only by name, in accepted.json, with its reason.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { here, open, root, start } from "./browser.mjs";

/** part: [screen of the reference, selector there, selector in the gallery, "text" when only the letters are compared] */
const parts = {
  "primary button": ["home", 'main a:has-text("Nova transcrição")', '.cb-button--primary:has-text("Nova transcrição")'],
  "strong button": ["home", 'main a:has-text("Continuar tarefa")', '.cb-button--strong:has-text("Aplicar")'],
  "secondary button": ["home", 'main a:has-text("Importar mídia")', '.cb-button--secondary:has-text("Dividir")'],
  "danger button": ["transcription-progress", 'button:has-text("Cancelar")', '.cb-button--danger:has-text("Remover")'],
  "icon button": ["transcript-editor", '[aria-label="Desfazer"]', '[aria-label="Desfazer"]', "shape"],
  "solid icon button": [
    "transcript-editor",
    '[aria-label="Pausar"]',
    '.cb-icon-button--filled[aria-label="Reproduzir"]',
    "shape",
  ],
  field: ["transcript-editor", 'input[value="00:14:32,480"]', ".cb-field input.cb-input"],
  "label of a field": [
    "transcript-editor",
    'label:has(input[value="00:14:32,480"]) > span',
    ".cb-field > label",
    "text",
  ],
  "menu item": ["home", 'nav a:has-text("Projetos")', '.example .cb-shell__nav a:has-text("Projetos")', "text"],
  "current menu item": [
    "home",
    "nav a[aria-current]",
    "#root > .cb-frame > .cb-shell > .cb-shell__nav a[aria-current]",
  ],
  step: ["transcript-editor", 'nav a:has-text("Falantes")', '.cb-tabs a:has-text("Falantes")'],
  "current step": [
    "transcript-editor",
    'nav[aria-label="Etapas do projeto"] a[aria-current]',
    ".cb-tabs a[aria-current]",
  ],
  "title of a screen": ["home", "h1", ".example .cb-page-header h1", "text"],
  "title of a panel": [
    "transcript-editor",
    'main :text-is("Trecho 212")',
    '.example .cb-panel h2:text-is("Trecho 212")',
    "text",
  ],
  "chosen option": [
    "transcript-editor",
    '[aria-pressed="true"]:has-text("1x")',
    '.cb-segmented input:checked + span:text-is("1x")',
    "text",
  ],
  chip: ["import-media", ':text-is("MP3")', ".cb-chip--neutral", "text"],
  "header of a table": ["home", "th", ".example th", "text"],
  "first cell of a table": ["home", "tbody th", ".example tbody th", "text"],
  "transcribed speech": [
    "transcript-editor",
    ':text-is("The spring before the bridge closed.")',
    ".cb-segment p",
    "text",
  ],
  "name of a speaker": [
    "transcript-editor",
    ':text-is("Tomás") >> nth=0',
    '.cb-segment .cb-speaker:text-is("Tomás")',
    "text",
  ],
  "word being spoken": ["transcript-editor", ':text-is("wait")', ".cb-segment .is-now", "colour"],
  "uncertain word": ["transcript-editor", ':text-is("comporta")', ".cb-segment .is-uncertain", "colour"],
  "status bar": ["home", ':text-is("Metal, Apple M3 Pro")', '.cb-shell__status span:has-text("Metal")', "text"],
  "state of privacy": ["home", ':text-is("Tudo neste computador")', ".cb-privacy__text", "text"],
};
const text = ["color", "font-family", "font-size", "font-weight"];
const box = ["background-color", "border-top-color", "border-top-left-radius", "padding-left", "height"];
const kinds = {
  text,
  colour: ["color", "background-color"],
  shape: ["color", ...box.filter((name) => name !== "padding-left")],
  all: [...text, ...box],
};

const read = (locator, names) =>
  locator.first().evaluate((element, props) => {
    const style = getComputedStyle(element);
    const see = (value) => (value === "rgba(0, 0, 0, 0)" ? "none" : value);
    return Object.fromEntries(
      props.map((name) => {
        if (name === "height") return [name, `${Math.round(element.getBoundingClientRect().height)}px`];
        if (name === "font-family") return [name, style.fontFamily.split(",")[0].replaceAll('"', "")];
        if (name === "border-top-color")
          return [name, parseFloat(style.borderTopWidth) ? style.borderTopColor : "none"];
        return [name, see(style.getPropertyValue(name))];
      }),
    );
  }, names);

const accepted = JSON.parse(readFileSync(join(here, "accepted.json"), "utf8"));
const used = new Set();
const { browser, address, stop } = await start();
let failed = 0;
let compared = 0;
try {
  for (const theme of ["light", "dark"]) {
    const kit = await open(browser, address, `/settings/components?theme=${theme}`);
    const pages = {};
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    for (const [name, [screen, there, here_, kind = "all"]] of Object.entries(parts)) {
      const file = theme === "dark" ? `${screen}-dark` : screen;
      if (theme === "dark" && !["home", "transcript-editor"].includes(screen)) continue;
      if (!pages[file]) {
        pages[file] = await context.newPage();
        await pages[file].goto(pathToFileURL(join(root, `design/screens/${file}.html`)).href);
        await pages[file].evaluate(() => document.fonts.ready);
      }
      const [want, have] = await Promise.all([
        read(pages[file].locator(there), kinds[kind]),
        read(kit.locator(here_), kinds[kind]),
      ]);
      for (const property of kinds[kind]) {
        compared += 1;
        if (want[property] === have[property]) continue;
        const known = accepted.find((a) => a.part === name && a.property === property);
        if (known) used.add(known);
        else {
          failed += 1;
          console.log(
            `FAIL ${name}, ${theme}: ${property} is ${have[property]}, and ${want[property]} in the reference`,
          );
        }
      }
    }
  }
  for (const one of accepted)
    if (!used.has(one))
      ((failed += 1), console.log(`FAIL accepted.json: "${one.part}, ${one.property}" is no longer different`));
  console.log(
    `likeness: ${compared} values of ${Object.keys(parts).length} parts, ${accepted.length} accepted differences, ${failed} faults`,
  );
} finally {
  await stop();
}
process.exit(failed ? 1 : 0);
