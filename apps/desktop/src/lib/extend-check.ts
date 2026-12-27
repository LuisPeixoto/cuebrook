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
