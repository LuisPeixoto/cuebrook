import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@cuebrook/ui/styles.css";
import "./app.css";
import { App } from "./App.tsx";
import { backend } from "./lib/backend.ts";
import { views } from "./lib/checked-views.ts";
import { openLibrary } from "./lib/library.ts";
import { go, parseRoute } from "./lib/router.ts";
import { restartCheck } from "./lib/restart-check.ts";
import { selfCheck } from "./lib/self-check.ts";
import { defaults, readSettings, type Settings } from "./lib/settings.ts";

async function start() {
  let settings: Settings = defaults;
  let problem: string | undefined;
  try {
    settings = readSettings(await backend.loadSettings());
  } catch (error) {
    problem = String(error);
  }
  const { query } = parseRoute(location.hash.slice(1));
  const library = await openLibrary(query);
  const task = await backend.selfCheckTask();
  if (!location.hash) {
    const { startup, lastProject, welcomed } = settings;
    // Someone who already has a model, or is only being checked, is not a beginner.
    const models = welcomed === "no" && !task ? await library.readModels().catch(() => null) : null;
    const beginner = !!models && !models.own.length && models.models.every((model) => model.state !== "installed");
    if (beginner) go({ page: "welcome" });
    else go(startup === "last" && lastProject ? { page: "project", project: lastProject } : { page: "home" });
  }
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App initial={settings} problem={problem} library={library} />
    </StrictMode>,
  );
  // "views:analysis|library" measures only some of them, while a screen is being made.
  const [kind, some] = task?.split(":") ?? [];
  if (kind === "views")
    await selfCheck(backend, some ? views.filter((view) => new RegExp(some).test(view.route)) : views);
  else if (task) await restartCheck(backend, library, task);
}
void start();
