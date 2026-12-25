import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@cuebrook/ui/styles.css";
import "./app.css";
import { App } from "./App.tsx";
import { backend } from "./lib/backend.ts";
import { views } from "./lib/checked-views.ts";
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
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App initial={settings} problem={problem} />
    </StrictMode>,
  );
  const task = await backend.selfCheckTask();
  if (task === "views") await selfCheck(backend, views);
  else if (task) await restartCheck(backend, task);
}
void start();
