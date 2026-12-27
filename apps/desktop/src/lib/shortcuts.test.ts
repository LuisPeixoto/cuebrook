import { describe, expect, it } from "vitest";
import { comboOf, conflictsOf, defaultKeys, drawKeys, readKeys } from "./shortcuts.ts";

const press = (key: string, code: string, more: Partial<KeyboardEvent> = {}) =>
  ({ key, code, getModifierState: () => false, ...more }) as KeyboardEvent;

describe("shortcuts", () => {
  it("names a combination the same way on every system", () => {
    expect(comboOf(press("b", "KeyB", { metaKey: true }), true)).toBe("Mod+B");
    expect(comboOf(press("b", "KeyB", { ctrlKey: true }), false)).toBe("Mod+B");
    expect(comboOf(press(" ", "Space", { ctrlKey: true }), true)).toBe("Ctrl+Space");
    expect(comboOf(press("<", "Comma", { metaKey: true, shiftKey: true }), true)).toBe("Mod+Shift+Comma");
    expect(comboOf(press("1", "Digit1", { ctrlKey: true }), false)).toBe("Mod+1");
  });
  it("never takes a letter written with AltGr, nor a key that only changes others", () => {
    const altGr = { ctrlKey: true, altKey: true, getModifierState: (name: string) => name === "AltGraph" };
    expect(comboOf(press("@", "KeyQ", altGr), false)).toBeNull();
    expect(comboOf(press("Shift", "ShiftLeft"), true)).toBeNull();
  });
  it("has no conflict by default, on any system", () => {
    expect(conflictsOf(defaultKeys, true)).toEqual([]);
    expect(conflictsOf(defaultKeys, false)).toEqual([]);
  });
  it("tells who already has a combination", () => {
    const keys = { ...defaultKeys, join: "Mod+B", tasks: "Mod+Shift+5", find: "Mod+C" };
    expect(conflictsOf(keys, true)).toEqual([
      { action: "join", with: "split" },
      { action: "find", with: "writing" },
      { action: "tasks", with: "system" },
    ]);
  });
  it("draws the keys of each system and refuses what is not a combination", () => {
    expect(drawKeys("Mod+Shift+ArrowLeft", "Espaço", true)).toEqual(["⌘", "⇧", "←"]);
    expect(drawKeys("Ctrl+Space", "Espaço", false)).toEqual(["Ctrl", "Espaço"]);
    expect(readKeys({ split: "Mod+D", nothing: "Mod+D", join: "<b>", next: 3 })).toEqual({ split: "Mod+D" });
  });
});
