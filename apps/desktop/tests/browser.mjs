// What the browser tests share: the built interface served locally, and one browser to open it.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { preview } from "vite";

export const here = dirname(fileURLToPath(import.meta.url));
export const root = resolve(here, "../../..");
const sample = readFileSync(resolve(here, "../src/lib/sample-ids.ts"), "utf8").match(/[0-9a-f]{8}-[0-9a-f-]{27}/g);
export const [project, emptyProject, running, done] = sample;
/** The same pages the app measures in itself (src/lib/checked-views.ts). */
export const pages = [
  "/welcome",
  "/welcome?step=2",
  "/welcome?step=3",
  "/home",
  "/home?empty=1",
  "/home?trouble=library-damaged",
  "/projects",
  "/projects?shelf=bin",
  `/project/${project}`,
  `/project/${emptyProject}`,
  `/project/${project}/settings`,
  `/project/${project}/import`,
  "/import",
  "/import?empty=1",
  "/models",
  "/models?empty=1",
  "/models/benchmark",
  "/models/benchmark?empty=1",
  "/models/whisper-base",
  "/models/whisper-large-v3-turbo-q5",
  "/history",
  "/history?empty=1",
  "/notices",
  "/notices?empty=1",
  "/glossaries",
  "/glossaries?empty=1",
  "/subtitles",
  "/subtitles?empty=1",
  `/media/00000000-0000-7000-8000-00000000aced/transcript`,
  `/media/00000000-0000-7000-8000-00000000aced/translation`,
  `/media/00000000-0000-7000-8000-00000000aced/speakers`,
  `/media/00000000-0000-7000-8000-00000000aced/find?q=the`,
  `/media/00000000-0000-7000-8000-00000000aced/changes`,
  `/media/00000000-0000-7000-8000-00000000aced/export`,
  `/media/00000000-0000-7000-8000-00000000aced/captions`,
  `/media/00000000-0000-7000-8000-00000000aced/style`,
  `/media/00000000-0000-7000-8000-00000000aced/check`,
  `/media/00000000-0000-7000-8000-00000000aced/video`,
  "/library",
  "/library?q=river",
  "/backup",
  "/backup?empty=1",
  `/media/00000000-0000-7000-8000-00000000aced/languages`,
  `/media/00000000-0000-7000-8000-00000000aced/compare`,
  `/media/00000000-0000-7000-8000-00000000aced/translate`,
  "/providers",
  "/providers?empty=1",
  "/settings/performance?empty=1",
  "/tasks",
  "/tasks?empty=1",
  `/transcribe?project=${project}`,
  "/transcribe?empty=1",
  `/task/${running}`,
  `/task/${done}`,
  ...["general", "shortcuts", "performance", "privacy", "diagnostics", "components", "about"].map(
    (section) => `/settings/${section}`,
  ),
];
/** The light browser of Playwright, that has no window, when it is installed. Otherwise the Chrome of the computer. */
function lightBrowser() {
  const cache =
    {
      darwin: join(homedir(), "Library/Caches/ms-playwright"),
      win32: join(process.env.LOCALAPPDATA ?? "", "ms-playwright"),
    }[process.platform] ?? join(homedir(), ".cache/ms-playwright");
  if (!existsSync(cache)) return { channel: "chrome" };
  const shells = readdirSync(cache).filter((name) => name.startsWith("chromium_headless_shell"));
  const files = shells.flatMap((name) =>
    readdirSync(join(cache, name))
      .filter((inner) => inner.startsWith("chrome-headless-shell"))
      .map((inner) => join(cache, name, inner, `chrome-headless-shell${process.platform === "win32" ? ".exe" : ""}`)),
  );
  const executablePath = files.filter(existsSync).sort().at(-1);
  return executablePath ? { executablePath } : { channel: "chrome" };
}

export const withQuery = (page, query) => `${page}${page.includes("?") ? "&" : "?"}${query}`;

export async function start() {
  if (!existsSync(resolve(here, "../dist/index.html"))) throw new Error("Build the interface first: npm run build");
  const server = await preview({
    root: resolve(here, ".."),
    logLevel: "error",
    preview: { port: 0, host: "127.0.0.1", strictPort: false },
  });
  const browser = await chromium.launch({
    ...lightBrowser(),
    args: ["--force-color-profile=srgb", "--font-render-hinting=none"],
  });
  return {
    browser,
    address: server.resolvedUrls.local[0],
    async stop() {
      await browser.close();
      await new Promise((done) => server.httpServer.close(done));
    },
  };
}

/** Opens a view and waits until it is drawn with its font. */
export async function open(browser, address, route, viewport = { width: 1440, height: 900 }) {
  const context = await browser.newContext({ viewport, reducedMotion: "reduce", colorScheme: "light" });
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto(`${address}#${route}`);
  await page
    .waitForFunction((r) => document.documentElement.dataset.ready === r, route, { timeout: 15_000 })
    .catch(() => {
      throw new Error(`${route} did not open. ${errors[0] ?? "It gave no error."}`);
    });
  await page.evaluate(() => document.fonts.ready);
  return page;
}
