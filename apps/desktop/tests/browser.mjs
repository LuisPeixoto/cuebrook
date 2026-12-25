// What the browser tests share: the built interface served locally, and one Chrome to open it.
import { existsSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { preview } from "vite";

export const here = dirname(fileURLToPath(import.meta.url));
export const root = resolve(here, "../../..");
export const sections = ["general", "components", "about"];

export async function start() {
  if (!existsSync(resolve(here, "../dist/index.html"))) throw new Error("Build the interface first: npm run build");
  const server = await preview({
    root: resolve(here, ".."),
    logLevel: "error",
    preview: { port: 0, host: "127.0.0.1", strictPort: false },
  });
  const browser = await chromium.launch({
    channel: "chrome",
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
