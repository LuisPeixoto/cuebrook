import { fill, uiTextEn, uiTextPtBR } from "@cuebrook/ui";
import { describe, expect, it } from "vitest";
import { stretch } from "./index.tsx";
import { en } from "./messages.en.ts";
import { ptBR } from "./messages.pt-BR.ts";

const leaves = (node: object, path = ""): [string, string][] =>
  Object.entries(node).flatMap(([key, value]) =>
    typeof value === "string" ? [[path + key, value] as [string, string]] : leaves(value, `${path}${key}.`),
  );
const places = (text: string) => (text.match(/\{\w+\}/g) ?? []).sort();

describe.each([
  ["app", ptBR, en],
  ["kit", uiTextPtBR, uiTextEn],
])("catalogues of the %s", (_, one, two) => {
  it("have the same keys and the same places to fill, and no empty sentence", () => {
    const other = new Map(leaves(two));
    expect([...other.keys()].sort()).toEqual(
      leaves(one)
        .map(([key]) => key)
        .sort(),
    );
    for (const [key, text] of leaves(one)) {
      expect(text.trim(), key).not.toBe("");
      expect(places(other.get(key)!), key).toEqual(places(text));
    }
  });
});

describe("texts", () => {
  it("keep a forgotten place visible", () => {
    expect(fill("{a} de {b}", { a: 3 })).toBe("3 de {b}");
  });
  it("can be stretched to test the layout", () => {
    expect(stretch(ptBR).nav.settings.length).toBeGreaterThanOrEqual(Math.floor(ptBR.nav.settings.length * 1.4));
  });
});
