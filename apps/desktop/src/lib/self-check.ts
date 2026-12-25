import type { Backend } from "./backend.ts";
import { measure, measureFont, type Fault } from "./measure.ts";

export interface View {
  /** The address after `#`. */
  route: string;
  sizes: readonly (readonly [number, number])[];
}

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Opens each view in a frame of an exact size, inside the real webview, and measures it. */
async function look(route: string, [width, height]: readonly [number, number]): Promise<Fault[]> {
  const frame = document.createElement("iframe");
  frame.style.cssText = `position:fixed;left:0;top:0;border:0;width:${width}px;height:${height}px;visibility:hidden`;
  frame.src = `${location.pathname}#${route}`;
  document.body.append(frame);
  try {
    for (let tries = 0; tries < 200; tries += 1) {
      // On Windows, a frame that is still opening has a document with nothing inside.
      const doc = frame.contentDocument;
      if (doc?.documentElement?.dataset.ready === route) {
        await doc.fonts.ready;
        return [...measureFont(doc), ...measure(doc)];
      }
      await pause(50);
    }
    return [{ kind: "outside", where: route, detail: "the view did not open in 10 seconds" }];
  } finally {
    frame.remove();
  }
}

export async function selfCheck(backend: Backend, views: readonly View[]): Promise<void> {
  const lines = [`webview: ${navigator.userAgent}`, `window: ${innerWidth} × ${innerHeight} at ${devicePixelRatio}x`];
  let faults = 0;
  try {
    await document.fonts.ready;
    for (const view of views) {
      for (const size of view.sizes) {
        const found = await look(view.route, size);
        faults += found.length;
        lines.push(
          `${found.length ? "FAIL" : "ok"} ${view.route} ${size.join(" × ")}`,
          ...found.slice(0, 12).map((f) => `  ${f.kind}: ${f.where}: ${f.detail}`),
        );
      }
    }
  } catch (error) {
    faults += 1;
    lines.push(`FAIL ${error instanceof Error ? (error.stack ?? error.message) : String(error)}`);
  }
  lines.push(faults ? `${faults} faults` : "ready");
  await backend.finishSelfCheck(faults === 0, `${lines.join("\n")}\n`);
}
