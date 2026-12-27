import { describe, expect, it } from "vitest";
import { diff } from "./diff.ts";

const join = (list: ReturnType<typeof diff>, without: "in" | "out") =>
  list
    .filter((piece) => piece.kind !== without)
    .map((piece) => piece.text)
    .join("");

describe("diff", () => {
  it("shows only the words that changed", () => {
    expect(diff("The river does not weight.", "The river does not wait.")).toEqual([
      { text: "The river does not ", kind: "same" },
      { text: "weight.", kind: "out" },
      { text: "wait.", kind: "in" },
    ]);
  });
  it("gives back both texts to the letter, whatever they are", () => {
    for (const [before, after] of [
      ["", "new"],
      ["old", ""],
      ["a  b c", "b c\nd a"],
      ["河流 não espera", "não 河流 espera nada"],
      ["x ".repeat(2_000), "y ".repeat(2_000)],
    ]) {
      const list = diff(before, after);
      expect(join(list, "in")).toBe(before);
      expect(join(list, "out")).toBe(after);
    }
  });
});
