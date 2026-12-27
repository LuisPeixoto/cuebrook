import type { Library } from "./library.ts";
import { button, check, idle, press, step, until } from "./voice-check.ts";

/** A plugin that comes from a file, is allowed, makes a file, and then the command and the local API are turned on. Gives the password back. */
export async function extendAll(library: Library): Promise<string> {
  location.hash = "#/plugins";
  await press("Instalar de arquivo");
  const toggle = await until("the plugin", () =>
    document.querySelector<HTMLInputElement>("main tbody input[role=switch]"),
  );
  toggle.click();
  await press("Permitir e ativar", "dialog[open]");
  await until("the plugin that is on", () =>
    document.querySelector<HTMLInputElement>("main tbody input[role=switch]:checked"),
  );
  const [plugin] = await library.readPlugins();

  const project = (await library.read()).projects[0].id;
  const media = (await library.readProject(project)).media[0].id;
  location.hash = `#/transcribe?project=${project}&media=${media}`;
  await press("Transcrever 1");
  await until("the task", () => location.hash.startsWith("#/task"));
  await idle(library);
  await step(media, "export");
  await press("Criar 1 arquivo");
  await until("the file that was made", () => document.querySelector("main")?.textContent?.includes("Criados: "));

  location.hash = "#/settings/automation";
  await check("Instalar o comando cuebrook");
  await until("the command", () => document.querySelector("main input[role=switch]:checked"));
  await press("Escolher pasta");
  await until("the folder", () =>
    [...document.querySelectorAll<HTMLInputElement>("main input")].some((one) => /\/|\\/.test(one.value)),
  );
  await check("Transcrever tudo o que chegar em uma pasta");
  await check("Ligar a API local");
  await until("the password", button("Gerar nova senha"));
  const { command, api, port, watch } = await library.readAutomation();
  if (!watch.on) throw new Error("a second click undid the first one");
  return `plugin=${plugin.id} on=${plugin.on} command=${command.installed} api=${api} watch=${watch.on} port=${port} password=${await library.readPassword()}`;
}

/** Writes in a field as a person does, by the label of it. */
async function type(name: string, value: string) {
  const input = await until(`the field "${name}"`, () =>
    [...document.querySelectorAll("dialog[open] label")]
      .find((one) => one.textContent?.trim() === name)
      ?.parentElement?.querySelector("input"),
  );
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, value);
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

/** A project gets a password, closes, does not open with another one, and comes back with its text. */
export async function vaultAll(library: Library): Promise<string> {
  const { projects } = await library.read();
  const project = projects.find((one) => one.name === "Discurso")!.id;
  const media = (await library.readProject(project)).media[0].id;
  const words = async () => {
    const layer = await library.mainLayer(media);
    return (await library.readLayer(layer!)).lines.map((line) => line.segment?.text).join(" ");
  };
  const before = await words();
  location.hash = `#/project/${project}/settings`;
  await check("Criptografar este projeto");
  await type("Senha nova", "quatro palavras em ordem");
  await type("A mesma senha, outra vez", "quatro palavras em ordem");
  await press("Criptografar", "dialog[open]");
  await press("Fechar agora");
  await until("the closed one", () => document.querySelector("main .cb-panel .project-name"));
  if ((await library.read()).projects.some((one) => one.id === project)) throw new Error("it is still in the list");
  location.hash = `#/project/${project}`;
  await press("Abrir com senha");
  await type("Senha", "outra senha qualquer");
  await press("Abrir com senha", "dialog[open]");
  await until("the refusal", () => document.querySelector("dialog[open]")?.textContent?.includes("A senha não é esta"));
  await type("Senha", "quatro palavras em ordem");
  await press("Abrir com senha", "dialog[open]");
  await until("the open project", () => !document.querySelector("dialog[open]"));
  const after = await words();
  if (!before || before !== after) throw new Error(`the text is not the same: ${after}`);
  return `closed and opened, letters=${after.length}`;
}

/** Waits for what other programs bring, and says what came. */
export async function waitAll(library: Library): Promise<string> {
  const from = performance.now();
  for (;;) {
    const { projects } = await library.read();
    const inbox = projects.find((one) => one.name === "Entrada");
    if (inbox && inbox.media >= 2) {
      await idle(library);
      const { media } = await library.readProject(inbox.id);
      const texts = await Promise.all(media.map((one) => library.mainLayer(one.id)));
      return `brought=${media.length} texts=${texts.filter(Boolean).length}`;
    }
    if (performance.now() - from > 90_000) throw new Error(`nothing arrived: ${JSON.stringify(projects)}`);
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
}

/** Finds a new version, brings it, and lets it go in. The app leaves at the end, so nothing is said when it works. */
export async function updateAll(library: Library): Promise<string> {
  location.hash = "#/settings/updates";
  await press("Buscar agora");
  await until("the new version", () => document.querySelector("main")?.textContent?.includes("já saiu"));
  await until("the glossary that can be updated", button("Atualizar", "main tbody"));
  await press("Atualizar", "main tbody");
  await until("the glossary that arrived", () =>
    document.querySelector("main tbody")?.textContent?.includes("Vale ao reabrir"),
  );
  await press("Baixar");
  await until("the version that is ready", button("Instalar ao fechar"));
  await press("Instalar ao fechar");
  await until("the version that waits", button("Não instalar ao fechar"));
  const { app } = await library.readUpdates();
  return `ready=${app?.ready} waiting=${app?.waiting}`;
}

/** Leaves the computer, and keeps only the choices. The app closes at the end. */
export async function leaveAll(): Promise<string> {
  location.hash = "#/settings/privacy";
  await press("Desinstalar");
  await until("the choices", () => document.querySelectorAll("dialog[open] .cb-check").length === 5);
  for (const name of ["Manter projetos", "Fazer um backup antes"])
    [...document.querySelectorAll<HTMLElement>("dialog[open] label")]
      .find((one) => one.textContent?.trim().startsWith(name))!
      .click();
  await until("the warning", () => document.querySelector("dialog[open]")?.textContent?.includes("para sempre"));
  await press("Desinstalar", "dialog[open]");
  await new Promise((resolve) => setTimeout(resolve, 20_000));
  throw new Error("the app did not leave");
}
