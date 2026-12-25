import type { Backend } from "./backend.ts";

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** What a person would see, in one line. */
function shown(): string {
  const { theme, text, contrast, motion } = document.documentElement.dataset;
  const notice = document.querySelector(".cb-notice") ? "yes" : "no";
  return `theme=${theme} text=${text} contrast=${contrast} motion=${motion} language=${document.documentElement.lang} notice=${notice}`;
}

async function until<T>(what: string, find: () => T | null | undefined | false): Promise<T> {
  for (let tries = 0; tries < 1200; tries += 1) {
    const found = find();
    if (found) return found;
    await pause(50);
  }
  const rows = [...document.querySelectorAll("main tbody tr")].map((row) =>
    (row as HTMLElement).innerText.replace(/\s+/g, " "),
  );
  const seen = rows.length ? rows.join(" | ") : document.querySelector("main")?.innerText.slice(0, 600);
  throw new Error(`${what} did not appear: ${counted()} ${seen}`);
}
const chips = (kind: string) => document.querySelectorAll(`main table .cb-chip--${kind}`).length;

/** From the start screen to a project with everything ready, by the same buttons a person uses. */
async function importAll(): Promise<string> {
  // An empty library shows one large button; one with projects shows a card.
  const choice = "main .cb-empty .cb-button--primary, main .cb-action";
  (await until("the choice of files", () => document.querySelector<HTMLElement>(choice))).click();
  await until(
    "the list of files",
    () => document.querySelector("main table") && !document.querySelector(".cb-progress"),
  );
  const listed = document.querySelectorAll("main tbody tr").length;
  (await until("the import", () => document.querySelector<HTMLButtonElement>("main .cb-button--full:enabled"))).click();
  await until("the project", () => /^#\/project\/[^/]+$/.test(location.hash) && document.querySelector("main table"));
  await until("the preparation", () => chips("positive") > 0 && chips("info") === 0);
  return `listed=${listed} ${counted()}`;
}

/** What is there after the app was opened again. */
async function openFirst(): Promise<string> {
  (await until("the project", () => document.querySelector<HTMLAnchorElement>(".project-card a"))).click();
  await until("the media", () => document.querySelector("main table") && chips("info") === 0);
  await until("the pictures", () => document.querySelector("main .cb-picture img"));
  await until("the waveform", () => document.querySelector("main .cb-wave"));
  return counted();
}
/** The whole first run, with a model that is already here: what a person sees until the first text. */
async function firstRun(): Promise<string> {
  location.hash = "#/welcome";
  const main = () => document.querySelector<HTMLButtonElement>(".welcome-actions .cb-button--primary:enabled");
  const title = () => document.querySelector("h1")?.textContent;
  const first = await until("the choice of a model", () => main() && title());
  main()!.click();
  await until("the next step", () => title() !== first && main());
  main()!.click();
  (await until("the sample", () => document.querySelector<HTMLButtonElement>(".cb-button--strong:enabled"))).click();
  await until("the text", () => document.querySelector(".welcome .text-transcript, .welcome .cb-notice"));
  return document.querySelector(".welcome main")!.textContent ?? "";
}

/** From the project to a saved subtitle, by the same buttons a person uses. */
async function transcribeAll(outside = false): Promise<string> {
  (await until("the project", () => document.querySelector<HTMLAnchorElement>(".project-card a"))).click();
  (
    await until("the way in", () => document.querySelector<HTMLAnchorElement>('main a[href*="/transcribe?project="]'))
  ).click();
  if (outside) {
    const place = await until(
      "the services",
      () => document.querySelectorAll<HTMLElement>("main .cb-segmented label")[1],
    );
    place.click();
  }
  (await until("the start", () => document.querySelector<HTMLButtonElement>("main .cb-button--full:enabled"))).click();
  if (outside) {
    const send = () => document.querySelector<HTMLButtonElement>("dialog[open] .cb-button--primary:enabled");
    (await until("the question before sending", send)).click();
  }
  await until("the text", () => {
    const trouble = document.querySelector("main .cb-notice--negative");
    if (trouble) throw new Error(trouble.textContent ?? "");
    return location.hash.startsWith("#/task/") && document.querySelector(".passages li");
  });
  await until("the end", () => !document.querySelector(".big-progress"));
  for (const format of ["txt", "srt"]) {
    const labels = [...document.querySelectorAll<HTMLElement>("main .cb-segmented label")];
    labels.find((label) => label.textContent?.toLowerCase() === format)!.click();
    await pause(100);
    document.querySelector<HTMLButtonElement>("main .cb-button--strong")!.click();
    await until(`the ${format} file`, () => document.querySelector("main p[role=status]")?.textContent);
  }
  return [...document.querySelectorAll(".passages .text-transcript")].map((part) => part.textContent).join(" ");
}
const counted = () =>
  `media=${document.querySelectorAll("main tbody tr").length} ready=${chips("positive")} picture-only=${chips("neutral")} failed=${chips("negative")}`;

/** Uses the controls of the settings, so the way from a click to the disk is the real one. */
export async function restartCheck(backend: Backend, task: string): Promise<void> {
  let passed = true;
  let extra = "";
  try {
    for (let tries = 0; tries < 200 && !document.documentElement.dataset.ready; tries += 1) await pause(50);
    if (task === "choose") {
      location.hash = "#/settings/general";
      await until("the themes", () => document.querySelector(".themes input"));
      const themes = document.querySelectorAll<HTMLInputElement>(".themes input");
      const languages = document.querySelector<HTMLSelectElement>("select");
      if (!themes[1] || !languages) throw new Error("The controls are not on screen.");
      themes[1].click();
      await pause(200);
      languages.value = "en";
      languages.dispatchEvent(new Event("change", { bubbles: true }));
      await pause(800);
    }
    if (task === "import") extra = await importAll();
    if (task === "library") extra = await openFirst();
    if (task === "welcome") extra = await firstRun();
    if (task === "service") extra = await transcribeAll(true);
    if (task === "transcribe") extra = await transcribeAll();
  } catch (error) {
    passed = false;
    extra = error instanceof Error ? `${error.message}\n${error.stack}` : String(error);
  }
  await backend.finishSelfCheck(passed, `${extra || shown()}\n`);
}
