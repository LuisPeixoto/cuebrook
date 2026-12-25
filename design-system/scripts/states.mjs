// Takes the picture of the board of states, in both themes, into design/states/. Uses the Chrome of the computer.
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";
import { createServer } from "vite";

const out = fileURLToPath(new URL("../../design/states/", import.meta.url));
mkdirSync(out, { recursive: true });
const server = await createServer({
  configFile: fileURLToPath(new URL("../vite.config.ts", import.meta.url)),
  logLevel: "error",
  server: { port: 0 },
});
await server.listen();
const browser = await chromium.launch({ channel: "chrome", args: ["--force-color-profile=srgb"] });
try {
  for (const theme of ["light", "dark"]) {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, reducedMotion: "no-preference" });
    await page.goto(`${server.resolvedUrls.local[0]}?states&theme=${theme}`);
    await page.getByRole("heading", { level: 1 }).waitFor();
    await page.evaluate(() => document.fonts.ready);
    const tools = await page.context().newCDPSession(page);
    await tools.send("DOM.enable");
    await tools.send("CSS.enable");
    const { root } = await tools.send("DOM.getDocument", { depth: 0 });
    for (const state of ["hover", "focus-visible", "active"]) {
      const { nodeIds } = await tools.send("DOM.querySelectorAll", {
        nodeId: root.nodeId,
        selector: [".cb-button", "input", ".cb-segment", ".cb-segment p span:nth-child(5) button"]
          .map((part) => `[data-force="${state}"] ${part}`)
          .join(),
      });
      const forcedPseudoClasses = state === "focus-visible" ? ["focus", state] : [state];
      for (const nodeId of nodeIds) await tools.send("CSS.forcePseudoState", { nodeId, forcedPseudoClasses });
    }
    // Every animation stops at the same moment, so the same board always gives the same picture.
    await page.evaluate(() => {
      for (const animation of document.getAnimations()) {
        animation.pause();
        animation.currentTime = 600;
      }
    });
    const png = (await page.screenshot({ fullPage: true })).toString("base64");
    const webp = await page.evaluate(async (data) => {
      const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${data}`)).blob());
      const canvas = new OffscreenCanvas(image.width, image.height);
      canvas.getContext("2d").drawImage(image, 0, 0);
      const bytes = new Uint8Array(
        await (await canvas.convertToBlob({ type: "image/webp", quality: 0.9 })).arrayBuffer(),
      );
      return btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(""));
    }, png);
    writeFileSync(`${out}components-${theme}.webp`, Buffer.from(webp, "base64"));
    if (process.env.PNG) writeFileSync(`${process.env.PNG}/states-${theme}.png`, Buffer.from(png, "base64"));
  }
} finally {
  await browser.close();
  await server.close();
}
