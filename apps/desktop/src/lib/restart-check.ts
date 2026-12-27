import type { Backend } from "./backend.ts";
import type { Library } from "./library.ts";
import { extendAll, leaveAll, updateAll, vaultAll, waitAll } from "./extend-check.ts";
import { dubAll, liveAll, understandAll, voiceAll } from "./voice-check.ts";

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** What a person would see, in one line. */
function shown(): string {
  const { theme, text, contrast, motion } = document.documentElement.dataset;
  const notice = document.querySelector(".cb-notice") ? "yes" : "no";
  return `theme=${theme} text=${text} contrast=${contrast} motion=${motion} language=${document.documentElement.lang} notice=${notice}`;
}

/** The address changes a moment before the page does, and what is on screen until then is of the page before. */
const arrived = () => document.documentElement.dataset.ready === location.hash.slice(1);

async function until<T>(what: string, find: () => T | null | undefined | false): Promise<T> {
  // By the clock: a window behind others has slow timers, and counting them would wait for many minutes.
  for (const end = performance.now() + 60_000; performance.now() < end;) {
    const found = arrived() && find();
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
  // Many files go to the list of tasks, and one goes to its own page.
  await until("the way of the task", () => /^#\/tasks?(\/|$)/.test(location.hash));
  if (location.hash === "#/tasks") {
    await until("the end of all", () => chips("positive") > 1 && !chips("info") && !chips("neutral"));
    return `done=${chips("positive")}`;
  }
  await until("the text", () => {
    const trouble = document.querySelector("main .cb-notice--negative");
    if (trouble) throw new Error(trouble.textContent ?? "");
    return location.hash.startsWith("#/task/") && document.querySelector(".passages li");
  });
  await until("the end", () => !document.querySelector(".big-progress"));
  document.querySelector<HTMLButtonElement>("main .cb-button--strong")!.click();
  for (const format of ["txt", "srt"]) {
    await until("the formats", () => document.querySelector("dialog[open] .cb-segmented"));
    const labels = [...document.querySelectorAll<HTMLElement>("dialog[open] .cb-segmented label")];
    labels.find((label) => label.textContent?.toLowerCase() === format)!.click();
    await pause(100);
    document.querySelector<HTMLButtonElement>("dialog[open] .cb-button--primary")!.click();
    await until(`the ${format} file`, () => document.querySelector("dialog[open] p[role=status]")?.textContent);
  }
  return [...document.querySelectorAll(".passages .text-transcript")].map((part) => part.textContent).join(" ");
}
/** From a transcript that is ready to its translation, with the model of this computer. */
async function translateAll(): Promise<string> {
  (await until("the project", () => document.querySelector<HTMLAnchorElement>(".project-card a"))).click();
  (await until("the transcript", () => document.querySelector<HTMLAnchorElement>('main a[href*="/task/"]'))).click();
  (await until("the way in", () => document.querySelector<HTMLAnchorElement>('main a[href$="/translate"]'))).click();
  (await until("the start", () => document.querySelector<HTMLButtonElement>("main .cb-button--full:enabled"))).click();
  await until("the translation", () => {
    const trouble = document.querySelector("main .cb-notice--negative");
    if (trouble) throw new Error(trouble.textContent ?? "");
    return location.hash.includes("/translation") && document.querySelector(".cb-segment--two");
  });
  const texts = () =>
    [...document.querySelectorAll<HTMLElement>(".cb-segment--two .cb-segment__text:nth-of-type(2)")].map(
      (part) => part.innerText,
    );
  await until("every passage", () => texts().length > 0 && texts().every((text) => text.trim()));
  // It is corrected by hand, and then the change is undone.
  const field = () => document.querySelector<HTMLTextAreaElement>(".cb-segment textarea");
  document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  const box = await until("the field", field);
  const set = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")!.set!;
  set.call(box, "Escrito à mão.");
  box.dispatchEvent(new Event("input", { bubbles: true }));
  await pause(50);
  box.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  await until("the change", () => texts()[0].includes("Escrito à mão."));
  document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "z", ctrlKey: true, bubbles: true }));
  await until("the text of before", () => !texts()[0].includes("Escrito à mão."));
  return texts().join(" ");
}
const write = (field: HTMLInputElement, value: string) => {
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(field, value);
  field.dispatchEvent(new Event("input", { bubbles: true }));
};
const press = (key: string, code: string) => {
  const mac = /Mac/.test(navigator.platform);
  const target = document.activeElement ?? document.body;
  target.dispatchEvent(new KeyboardEvent("keydown", { key, code, metaKey: mac, ctrlKey: !mac, bubbles: true }));
};
const button = (label: string, inside = "main") =>
  [...document.querySelectorAll<HTMLElement>(`${inside} button:enabled, ${inside} a`)].find((one) =>
    (one.getAttribute("aria-label") ?? one.innerText).trim().startsWith(label),
  );

/** The editor with the real sound and the real library: hear, cut, undo, name, replace, export, keep a copy and share. */
async function editAll(): Promise<string> {
  (await until("the project", () => document.querySelector<HTMLAnchorElement>(".project-card a"))).click();
  (await until("the transcript", () => document.querySelector<HTMLAnchorElement>('main a[href*="/task/"]'))).click();
  const way = await until("the media", () => document.querySelector<HTMLAnchorElement>('main a[href$="/translate"]'));
  const media = way.hash.split("/")[2];
  const step = (name: string) => (location.hash = `#/media/${media}/${name}`);
  step("transcript");
  const rows = () => [...document.querySelectorAll<HTMLElement>(".cb-segment")];
  await until("the passages", () => rows().length > 0);
  await until("the waveform", () => document.querySelector(".cb-timeline .cb-wave rect"));
  const count = rows().length;
  const words = [...rows()[0].querySelectorAll<HTMLButtonElement>("p button")];
  if (words.length < 4) throw new Error("the passage has no words");
  // The sound is real, with no volume. The mark in the word is what a person sees when it begins.
  const third = words[3];
  const clicked = performance.now();
  third.click();
  await until("the word that is spoken", () => third.classList.contains("is-now"));
  const head = () => document.querySelector(".cb-timeline__rows > strong")?.textContent;
  const from = head();
  await until("the sound that goes on", () => head() !== from);
  const moved = Math.round(performance.now() - clicked);
  press("b", "KeyB");
  await until("the two passages", () => rows().length === count + 1);
  press("z", "KeyZ");
  await until("the passage of before", () => rows().length === count);

  step("speakers");
  (
    await until("the way to name", () =>
      [...document.querySelectorAll<HTMLButtonElement>("main .cb-empty button")].at(-1),
    )
  ).click();
  write(await until("the name", () => document.querySelector<HTMLInputElement>("dialog[open] input")), "Kennedy");
  document.querySelector<HTMLElement>("dialog[open] .cb-button--primary")!.click();
  const all = await until("the person", () =>
    [...document.querySelectorAll<HTMLButtonElement>(".people .cb-panel button.cb-button")].at(-1),
  );
  all.click();
  await until("the lanes", () => document.querySelectorAll(".lanes button").length === count);

  location.hash = `#/media/${media}/find?q=country`;
  await until("what was found", () => document.querySelector(".cb-found"));
  write(document.querySelectorAll<HTMLInputElement>("main input[type=text], main input:not([type])")[1], "nation");
  (
    await until("the replacement", () => document.querySelector<HTMLElement>("main .cb-button--primary:enabled"))
  ).click();
  await until("nothing left to find", () => !document.querySelector(".cb-found"));

  step("changes");
  await until("the changes", () => document.querySelectorAll(".edits button").length >= 3);
  await until("the differences", () => document.querySelector(".differences .cb-ins"));

  step("export");
  for (const label of [
    ...(await until("the formats", () => {
      const found = document.querySelectorAll<HTMLElement>(".families label");
      return found.length > 9 && found;
    })),
  ]) {
    const box = label.querySelector<HTMLInputElement>("input");
    if (box && !box.checked) box.click();
  }
  (await until("the export", () => document.querySelector<HTMLElement>("main .cb-button--primary:enabled"))).click();
  await until("the files", () => document.querySelector("main [role=status]")?.textContent);

  location.hash = "#/library?q=nation";
  (await until("the moment", () => document.querySelector<HTMLAnchorElement>(".moment a"))).click();
  await until("the editor at the moment", () => document.querySelector(".cb-segment.is-selected"));

  location.hash = "#/backup";
  const pick = await until("the folder", () => document.querySelector<HTMLElement>("main .cb-panel .line .cb-button"));
  pick.click();
  const keep = await until("the backup", () => document.querySelector<HTMLElement>("main .cb-button--strong:enabled"));
  keep.click();
  await until("the copy", () => document.querySelector("main tbody .cb-button"));
  (await until("the share", () => document.querySelector<HTMLElement>("main .cb-button--primary:enabled"))).click();
  await until("the file of the project", () => {
    const said = document.querySelector("main > p[role=status]")?.textContent ?? "";
    return !said.includes("cuebackup") && said;
  });
  return `passages=${count} sound=${moved}ms`;
}

/** A project that comes from another computer, and then a library as it was in a backup. */
async function bringAll(): Promise<string> {
  location.hash = "#/backup";
  const pick = await until(
    "the way in",
    () => button(".cuebrook") ?? [...document.querySelectorAll<HTMLElement>("main .cb-panel button")].at(-1),
  );
  await until("the backups", () => document.querySelector("main tbody .cb-button"));
  pick.click();
  const link = () => document.querySelector<HTMLAnchorElement>('main a[href*="/project/"]');
  await until("the project that came", link);
  const project = link()!.hash;
  document.querySelector<HTMLElement>("main tbody .cb-button")!.click();
  (await until("the question", () => document.querySelector<HTMLElement>("dialog[open] .cb-button--danger"))).click();
  await until("the library of before", () => document.querySelector("main > p[role=status]")?.textContent);
  location.hash = "#/projects";
  await until("the projects", () => document.querySelector("main tbody tr"));
  const left = [...document.querySelectorAll<HTMLAnchorElement>("main tbody a")].some((one) => one.hash === project);
  return `came=${!!project} left=${left}`;
}

/** From a video with subtitles to finished files, and a piece watched before. */
async function renderAll(): Promise<string> {
  (await until("the project", () => document.querySelector<HTMLAnchorElement>(".project-card a"))).click();
  await until("the texts", () => document.querySelectorAll('main a[href*="/task/"]').length > 1);
  document.querySelector<HTMLAnchorElement>('main a[href*="/task/"]')!.click();
  const way = await until("the media", () => document.querySelector<HTMLAnchorElement>('main a[href$="/translate"]'));
  location.hash = `#/media/${way.hash.split("/")[2]}/video`;
  await until("the drawing", () => document.querySelector(".overlay img"));
  const [watch, queue] = [...document.querySelectorAll<HTMLElement>("main .cb-page-header button")];
  watch.click();
  const film = await until("the finished piece", () => {
    const film = document.querySelector<HTMLVideoElement>(".ready-film");
    return (film && film.readyState >= 1 && film) || document.querySelector("main .stack > .cb-notice--warning");
  });
  // Who runs the check knows where a piece that cannot be watched is right.
  const piece =
    film instanceof HTMLVideoElement
      ? `piece=${film.videoWidth}x${film.videoHeight} ${film.duration.toFixed(1)}s`
      : "piece=not-played";
  queue.click();
  await until("the word of the queue", () => document.querySelector('main [role=status] a[href="#/tasks"]'));
  location.hash = "#/tasks";
  await until("the video", () => chips("positive") > 2 && !chips("info") && !chips("neutral"));
  return piece;
}

/** The subtitles of every file of the project: over the video, in step with the sound, in a style and with a check. */
async function captionAll(): Promise<string> {
  (await until("the project", () => document.querySelector<HTMLAnchorElement>(".project-card a"))).click();
  await until("the texts", () => document.querySelectorAll('main a[href*="/task/"]').length > 1);
  document.querySelector<HTMLAnchorElement>('main a[href*="/task/"]')!.click();
  const way = await until("the media", () => document.querySelector<HTMLAnchorElement>('main a[href$="/translate"]'));
  location.hash = `#/media/${way.hash.split("/")[2]}/captions`;
  const files = await until("the files", () => {
    const options = [...document.querySelectorAll<HTMLOptionElement>(".cb-tabs select option")];
    return options.length > 1 && options.map((one) => one.value);
  });
  const said: string[] = [];
  for (const media of files) {
    location.hash = `#/media/${media}/captions`;
    await until("the subtitles", () => document.querySelector(".cb-cue") && location.hash.includes(media));
    const film = () => document.querySelector<HTMLVideoElement>(".stage video");
    const light = () => document.querySelector<HTMLImageElement>('.stage .cb-video > img[src*="/frame/"]');
    await until("the picture", () => (film()?.videoWidth ?? 0) > 0 || (light()?.naturalWidth ?? 0) > 0);
    await until("the drawing", () => document.querySelector(".overlay img"));
    const clock = () => {
      const text = document.querySelector(".numbers")?.textContent ?? "";
      const [hours, minutes, seconds] = text.replace(",", ".").split(":").map(Number);
      return (hours * 60 + minutes) * 60 + seconds;
    };
    const from = clock();
    document.querySelector<HTMLElement>(".cb-timeline .cb-icon-button--filled")!.click();
    await until("the sound that goes on", () => clock() > from + 1.5);
    const seen = light()?.src;
    const drift = film()?.videoWidth ? Math.abs(film()!.currentTime - clock()) : null;
    await pause(400);
    if (drift === null && light()?.src === seen) throw new Error("the light preview did not move");
    document.querySelector<HTMLElement>(".cb-timeline .cb-icon-button--filled")!.click();
    said.push(drift === null ? "light" : `drift=${Math.round(drift * 1000)}ms`);
  }
  location.hash = `#/media/${files[0]}/style`;
  await until("the styles", () => document.querySelectorAll(".sample img").length >= 5);
  document.querySelectorAll<HTMLElement>(".sample")[3].click();
  await until("the new look", () => document.querySelectorAll(".sample")[3].getAttribute("aria-pressed") === "true");
  document.querySelector<HTMLElement>("main .cb-button--primary")!.click();
  await until("the word that it was applied", () => document.querySelector("main [role=status]")?.textContent);
  location.hash = `#/media/${files[0]}/check`;
  await until("the check", () => document.querySelectorAll(".count").length === 5);
  return `files=${files.length} ${said.join(" ")} cues=${document.querySelector(".cb-page__description, main p")?.textContent}`;
}

const counted = () =>
  `media=${document.querySelectorAll("main tbody tr").length} ready=${chips("positive")} picture-only=${chips("neutral")} failed=${chips("negative")}`;

/** Uses the controls of the settings, so the way from a click to the disk is the real one. */
export async function restartCheck(backend: Backend, library: Library, task: string): Promise<void> {
  let passed = true;
  let extra = "";
  /** What broke in the page. Without it, a white screen says nothing. */
  const broken: string[] = [];
  addEventListener("error", (event) => broken.push(event.message));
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
    if (task === "translate") extra = await translateAll();
    if (task === "edit") extra = await editAll();
    if (task === "render") extra = await renderAll();
    if (task === "captions") extra = await captionAll();
    if (task === "bring") extra = await bringAll();
    if (task === "transcribe") extra = await transcribeAll();
    if (task === "voices") extra = await voiceAll(library);
    if (task === "live") extra = await liveAll(library);
    if (task === "dub") extra = await dubAll(library);
    if (task === "understand") extra = await understandAll(library);
    if (task === "extend") extra = await extendAll(library);
    if (task === "update") extra = await updateAll(library);
    if (task === "leave") extra = await leaveAll();
    if (task === "vault") extra = await vaultAll(library);
    if (task === "wait") extra = await waitAll(library);
  } catch (error) {
    passed = false;
    extra = [
      ...broken.slice(0, 3),
      error instanceof Error ? `${error.message}\n${error.stack}` : JSON.stringify(error),
    ].join("\n");
  }
  await backend.finishSelfCheck(passed, `${extra || shown()}\n`);
}
