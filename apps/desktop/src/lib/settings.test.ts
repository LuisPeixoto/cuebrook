import { describe, expect, it } from "vitest";
import { applySettings, defaults, readSettings } from "./settings.ts";

describe("settings", () => {
  it("keep what is known and repair the rest", () => {
    expect(readSettings({ theme: "dark", text: "enormous", language: "en", extra: 1 })).toEqual({
      ...defaults,
      theme: "dark",
      language: "en",
    });
  });
  it("survive anything that is not an object", () => {
    for (const bad of [null, undefined, 3, "dark", []]) expect(readSettings(bad)).toEqual(defaults);
  });
  it("follow the theme of the system only when asked", () => {
    const root = { dataset: {} } as HTMLElement;
    applySettings(defaults, root, true);
    expect(root.dataset.theme).toBe("dark");
    applySettings({ ...defaults, theme: "light" }, root, true);
    expect(root.dataset.theme).toBe("light");
    expect(root.lang).toBe("pt-BR");
  });
});
