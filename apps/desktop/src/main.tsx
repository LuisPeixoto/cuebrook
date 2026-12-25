import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@cuebrook/ui/styles.css";
import "./app.css";
import { App } from "./App.tsx";
import { backend } from "./lib/backend.ts";
import { views } from "./lib/checked-views.ts";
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
  if (await backend.selfCheckWanted()) await selfCheck(backend, views);
}
void start();
