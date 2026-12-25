import type { Backend } from "./backend.ts";

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** What a person would see, in one line. */
function shown(): string {
  const { theme, text, contrast, motion } = document.documentElement.dataset;
  const notice = document.querySelector(".cb-notice") ? "yes" : "no";
  return `theme=${theme} text=${text} contrast=${contrast} motion=${motion} language=${document.documentElement.lang} notice=${notice}`;
}

/** Uses the controls of the settings, so the way from a click to the disk is the real one. */
export async function restartCheck(backend: Backend, task: string): Promise<void> {
  let passed = true;
  try {
    for (let tries = 0; tries < 200 && !document.documentElement.dataset.ready; tries += 1) await pause(50);
    if (task === "choose") {
      const themes = document.querySelectorAll<HTMLInputElement>(".themes input");
      const languages = document.querySelector<HTMLSelectElement>("select");
      if (!themes[2] || !languages) throw new Error("The controls are not on screen.");
      themes[2].click();
      await pause(200);
      languages.value = "en";
      languages.dispatchEvent(new Event("change", { bubbles: true }));
      await pause(800);
    }
  } catch (error) {
    passed = false;
    console.error(error);
  }
  await backend.finishSelfCheck(passed, `${shown()}\n`);
}
