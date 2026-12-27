import type { Library } from "./library.ts";

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

export async function until<T>(what: string, find: () => T | null | undefined | false, seconds = 90): Promise<T> {
  // By the clock: a window behind others has slow timers.
  for (const end = performance.now() + seconds * 1000; performance.now() < end;) {
    const found = find();
    if (found) return found;
    const trouble = document.querySelector("main .cb-notice--negative");
    if (trouble) throw new Error(`${what}: ${trouble.textContent}`);
    await pause(50);
  }
  throw new Error(`${what} did not appear: ${document.querySelector("main")?.textContent?.slice(0, 900)}`);
}
/** A button by what is written on it, as a person finds it. */
export const button =
  (name: string, where = "main") =>
  () =>
    [...document.querySelectorAll<HTMLButtonElement>(`${where} button:enabled, ${where} a`)].find((one) =>
      one.textContent?.trim().startsWith(name),
    );
export const press = async (name: string, where?: string) => (await until(`"${name}"`, button(name, where))).click();
export const check = async (name: string) =>
  (
    await until(`the choice "${name}"`, () =>
      [...document.querySelectorAll<HTMLElement>("main label")].find((one) => one.textContent?.trim().startsWith(name)),
    )
  ).click();
export const step = async (media: string, name: string) => {
  location.hash = `#/media/${media}/${name}`;
  await until(`the page ${name}`, () => document.documentElement.dataset.ready?.includes(`/${name}`));
};
export const idle = async (library: Library) => {
  for (const end = performance.now() + 240_000; performance.now() < end;) {
    const tasks = await library.readTasks();
    const failed = tasks.find((one) => one.state === "failed");
    if (failed) throw new Error(`the task ${failed.kind} failed: ${JSON.stringify(failed.problem)}`);
    if (!tasks.some((one) => one.state === "running" || one.state === "waiting")) return;
    await pause(100);
  }
  throw new Error("the tasks never ended");
};

/** The people of a recording, its sound treated, and the text made again from what came out. */
export async function voiceAll(library: Library): Promise<string> {
  const project = (await library.read()).projects[0].id;
  const media = (await library.readProject(project)).media[0].id;
  location.hash = `#/transcribe?project=${project}&media=${media}`;
  await check("Identificar quem está falando");
  await press("Transcrever 1");
  await until("the task", () => location.hash.startsWith("#/task"));
  await idle(library);

  await step(media, "speakers");
  await until("the people", () => document.querySelectorAll(".people .cb-panel").length > 0);
  const people = (await library.readSpeakers(media)).length;
  const { turns } = await library.readVoices(media);

  await step(media, "audio");
  await press("Analisar o áudio");
  await until("what was heard", () => document.querySelector("main .cb-spans i"));
  await check("Remover silêncio");
  await check("Normalizar volume");
  await press("Aplicar tratamento");
  await until("the treated sound", () => document.querySelectorAll("main .cb-spans .cb-wave").length === 2);
  await idle(library);
  const sound = await library.readSound(media);
  if (!sound.treated || sound.treated.map.pieces.length < 2) throw new Error("no silence was removed");
  await check("Transcrever o áudio tratado");
  await pause(600);
  const first = await library.mainLayer(media);
  location.hash = `#/transcribe?project=${project}&media=${media}`;
  await press("Transcrever 1");
  await until("the second task", () => location.hash.startsWith("#/task"));
  await idle(library);
  const layers = (await library.readLayers(media)).filter((one) => one.kind === "transcript");
  const second = await library.mainLayer(media);
  if (layers.length !== 2 || !second || second === first) throw new Error("the second text is not in use");
  // The words after the pause are where they are in the original, and not where they were in the treated sound.
  const last = (await library.readLayer(second)).lines.at(-1)?.segment;
  await step(media, "results");
  await until("the comparison", () => document.querySelectorAll("main .tiles .cb-panel").length === 2);
  const loud = sound.treated.level.loudness ?? 0;
  return `people=${people} turns=${turns.length} loudness=${loud.toFixed(1)} removed=${sound.treated.map.pieces.length - 1} last=${last?.to}`;
}

/** A live session with a file in the place of the microphone, that ends in the project with its text. */
export async function liveAll(library: Library): Promise<string> {
  location.hash = "#/live";
  await until("the setup", () => document.querySelector("main .source"));
  await check("Som do computador");
  await check("Resposta rápida");
  await check("Todos sabem");
  const translate = [...document.querySelectorAll<HTMLSelectElement>("main select")].find((one) =>
    [...one.options].some((option) => option.textContent === "Não traduzir"),
  );
  const translates = !!translate && !translate.disabled;
  if (translates) {
    translate.value = "pt-BR";
    translate.dispatchEvent(new Event("change", { bubbles: true }));
  }
  await check("Abrir janela de legendas");
  const from = performance.now();
  await press("Começar");
  await until("the recording", () => document.querySelector("main .cb-recording"));
  await until("the first words", () => document.querySelector("main .cb-live"));
  const words = Math.round(performance.now() - from);
  await press("Marcar momento");
  await until("a whole sentence", () => document.querySelector("main .cb-live:not(.is-pending)"));
  if (translates) await until("its translation", () => document.querySelector("main .cb-live__other"));
  // From another page, the recording is still in sight.
  location.hash = "#/tasks";
  const badge = await until("the badge", () => document.querySelector<HTMLAnchorElement>(".cb-recording--badge"));
  badge.click();
  await press("Terminar");
  await until("the end", () => /^#\/live\/./.test(location.hash) && document.querySelector("main .cb-wave"));
  await idle(library);
  const media = location.hash.split("/")[2];
  const [file, layers] = [await library.readMedia(media), await library.readLayers(media)];
  const kinds = layers.map((one) => one.kind).sort();
  return `first=${words}ms tracks=${file.tracks.length} length=${file.probe.duration} layers=${kinds.join("+")}`;
}

/** The translation of the live session, said by a ready voice and mixed. */
export async function dubAll(library: Library): Promise<string> {
  const project = (await library.read()).projects[0].id;
  const files = (await library.readProject(project)).media;
  let media = "";
  for (const one of files)
    if ((await library.readLayers(one.id)).some((layer) => layer.kind === "translation")) media = one.id;
  if (!media) throw new Error("nothing is translated");
  await step(media, "dubbing");
  await press("Gerar");
  await pause(500);
  await idle(library);
  await until("the mixed sound", () =>
    document.querySelector<HTMLButtonElement>('main tbody button[aria-label="Ouvir esta fala"]:enabled'),
  );
  const layer = (await library.readLayers(media)).find((one) => one.kind === "translation")!;
  const dub = await library.readDub(media, layer.id);
  document.querySelector<HTMLButtonElement>('main tbody button[aria-label="Ouvir esta fala"]')!.click();
  const head = () => document.querySelector(".cb-timeline__rows > strong")?.textContent;
  const at = head();
  await until("the voice that goes on", () => head() !== at);
  await press("Salvar o áudio");
  await pause(500);
  await idle(library);
  return `lines=${dub.lines.length} states=${dub.lines.map((one) => one.state).join(",")} mixed=${dub.mixed}`;
}

/** What a model of this computer understands of the recording: a review, an analysis, names, and a search by meaning. */
export async function understandAll(library: Library): Promise<string> {
  const project = (await library.read()).projects[0].id;
  const media = (await library.readProject(project)).media[0].id;
  if (!(await library.mainLayer(media))) {
    location.hash = `#/transcribe?project=${project}&media=${media}`;
    await press("Transcrever 1");
    await until("the task", () => location.hash.startsWith("#/task"));
    await idle(library);
  }
  const layer = (await library.mainLayer(media))!;
  const before = JSON.stringify((await library.readLayer(layer)).lines);

  location.hash = "#/glossaries";
  await press("Adicionar geopolítica geral");
  await until("the terms", () => document.querySelectorAll("main tbody tr").length > 400);

  await step(media, "review");
  await press("Revisar");
  await until("the suggestions", () => document.querySelector("main .cb-progress"));
  await idle(library);
  const after = JSON.stringify((await library.readLayer(layer)).lines);
  if (before !== after) throw new Error("the review changed the text by itself");
  const { suggestions } = await library.readReview(layer);
  if (suggestions.length) {
    await press("Aceitar");
    await until("what was accepted", button("Desfazer"));
    await press("Desfazer");
    await until("what is open again", () => !button("Desfazer")());
    const text = (view: Awaited<ReturnType<Library["readLayer"]>>) =>
      view.lines.map((line) => line.segment?.text).join("|");
    const back = text(await library.readLayer(layer));
    const was = (JSON.parse(before) as { segment: { text: string } }[]).map((line) => line.segment.text).join("|");
    if (back !== was) throw new Error(`the text did not come back: ${back}`);
  }

  await step(media, "analysis");
  await press("Gerar análise");
  await press("Começar", "dialog[open]");
  await until("the start", () => document.querySelector("main .cb-progress"));
  await idle(library);
  await until("the summary", () => document.querySelector("main .summary a"));
  const { summary, pairs } = (await library.readAnalysis(media))!;

  await step(media, "context");
  await press("Procurar mais nomes");
  await until("the start", () => document.querySelector("main .cb-progress"));
  await idle(library);
  await until("the kinds of speech", () => document.querySelector("main .cb-marked .cb-chip"));
  const { names } = (await library.readContext(media))!;

  location.hash = "#/library?by=meaning&q=servir%20a%20p%C3%A1tria";
  await press("Atualizar índice");
  await pause(300);
  await idle(library);
  location.hash = "#/library?by=meaning&q=servir%20o%20pr%C3%B3prio%20pa%C3%ADs";
  await until("what was found by its meaning", () => document.querySelector("main .moment"));
  const found = document.querySelector("main .moment p")!.textContent;
  return `suggestions=${suggestions.length} facts=${summary!.facts.length} titles=${summary!.titles.length} pairs=${pairs.length} names=${names.length} found=${found} | ${summary!.facts.map((one) => one.text).join(" ")}`;
}
