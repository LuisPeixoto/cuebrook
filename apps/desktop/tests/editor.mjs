// The editor as a person uses it: a whole transcript reviewed without the mouse, and four hours of speech that scroll without a stop.
import { open, start } from "./browser.mjs";

const { browser, address, stop } = await start();
const mod = process.platform === "darwin" ? "Meta" : "Control";
const media = "00000000-0000-7000-8000-00000000aced";
const editor = `/media/${media}/transcript?theme=light`;
let failed = 0;
const check = (name, answer) => {
  if (answer) failed += 1;
  console.log(`${answer ? "FAIL" : "ok  "} ${name}${answer ? `: ${answer}` : ""}`);
};
const states = (page) => page.locator(".cb-segment .cb-review").allInnerTexts();
const texts = (page) => page.locator(".cb-segment__text > p").allInnerTexts();
const chosen = (page) => page.locator(".cb-segment.is-selected .cb-segment__text").first().innerText();
const clean = (text) => text.replace(/\s+/g, " ").trim();

const tests = {
  async "a whole transcript is reviewed with the keyboard alone"() {
    const page = await open(browser, address, editor);
    const count = (await states(page)).length;
    // An approved passage is opened again, corrected, cut and joined, and nothing touches the mouse.
    for (let at = 0; at < 5; at += 1) await page.keyboard.press(`${mod}+ArrowDown`);
    await page.keyboard.press("Enter");
    await page.keyboard.press("End");
    await page.keyboard.type(" Again.");
    await page.keyboard.press(`${mod}+Enter`);
    await page.waitForTimeout(150);
    if (!(await texts(page))[5].includes("Again.")) return "the correction was not kept";
    if ((await states(page))[5] !== "Aprovado") return "the passage was not approved after the correction";
    if (!clean(await chosen(page)).startsWith("The water, and")) return "it did not go to the next passage";
    for (let at = 0; at < 6; at += 1) await page.keyboard.press(`${mod}+ArrowUp`);
    for (let at = 0; at < count; at += 1) await page.keyboard.press(`${mod}+Enter`);
    await page.waitForTimeout(150);
    const left = (await states(page)).filter((state) => state !== "Aprovado").length;
    return left ? `${left} passages were left` : null;
  },
  async "a passage is cut at a word, joined again, and everything is undone"() {
    const page = await open(browser, address, editor);
    const before = (await texts(page)).map(clean);
    await page.getByRole("button", { name: "city", exact: true }).click();
    await page.keyboard.press(`${mod}+b`);
    await page.waitForFunction((n) => document.querySelectorAll(".cb-segment").length === n, before.length + 1);
    if (clean((await texts(page))[3]) !== "city to decide.") return `it was cut in "${(await texts(page))[3]}"`;
    await page.keyboard.press(`${mod}+j`);
    await page.waitForFunction((n) => document.querySelectorAll(".cb-segment").length === n, before.length);
    await page.keyboard.press(`${mod}+z`);
    await page.keyboard.press(`${mod}+z`);
    await page.waitForTimeout(100);
    const after = (await texts(page)).map(clean);
    return JSON.stringify(after) === JSON.stringify(before) ? null : "the text is not the one of before";
  },
  async "a click in a word plays from it, and the word that is spoken is marked"() {
    const page = await open(browser, address, editor);
    await page.getByRole("button", { name: "river", exact: true }).click();
    await page.waitForTimeout(150);
    const first = clean(await page.locator(".is-now").innerText());
    await page.waitForTimeout(900);
    const later = clean(await page.locator(".is-now").innerText());
    if (first !== "river") return `the mark was in "${first}"`;
    return later === first ? "the mark did not follow the sound" : null;
  },
  async "letters composed by the keyboard of the system are not cut by a shortcut"() {
    const page = await open(browser, address, editor);
    for (let at = 0; at < 5; at += 1) await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    const cdp = await page.context().newCDPSession(page);
    await cdp.send("Input.imeSetComposition", { text: "かわ", selectionStart: 2, selectionEnd: 2 });
    await cdp.send("Input.insertText", { text: "川" });
    await page.keyboard.press("Escape");
    await page.waitForTimeout(100);
    return (await texts(page))[5].includes("川") ? null : "what was composed was lost";
  },
  async "four hours of speech scroll without a stop"() {
    const page = await open(browser, address, editor.replace("?", "?long=1&"));
    const answer = await page.evaluate(async () => {
      const box = document.querySelector("[data-scroll]");
      const frames = [];
      let last = await new Promise(requestAnimationFrame);
      for (let step = 0; step < 240; step += 1) {
        box.scrollTop += 180;
        const now = await new Promise(requestAnimationFrame);
        frames.push(now - last);
        last = now;
      }
      const rows = document.querySelectorAll(".cb-segment").length;
      box.scrollTop = box.scrollHeight;
      await new Promise((done) => setTimeout(done, 400));
      frames.sort((a, b) => a - b);
      const lastRow = [...document.querySelectorAll(".cb-segment time")].at(-1)?.textContent;
      return { middle: frames[120], slow: frames[228], rows, lastRow };
    });
    console.log(
      `     frame ${answer.middle.toFixed(1)} ms, one in twenty over ${answer.slow.toFixed(1)} ms, ${answer.rows} rows drawn`,
    );
    if (answer.rows > 120) return `${answer.rows} rows were drawn at once`;
    if (!answer.lastRow?.startsWith("05:") && !answer.lastRow?.startsWith("04:"))
      return `the end was not reached: ${answer.lastRow}`;
    // The computers of the checks are slow and share the processor, so this only catches a list that stops.
    return answer.middle > 34 ? "the middle frame takes more than two turns of the screen" : null;
  },
};
for (const [name, test] of Object.entries(tests)) {
  check(name, await test().catch((error) => error.message.split("\n")[0]));
}
await stop();
process.exit(failed ? 1 : 0);
