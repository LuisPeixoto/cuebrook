import { describe, expect, it } from "vitest";
import { tree } from "../dialogs/ProjectDialogs.tsx";
import { en } from "./i18n/messages.en.ts";
import { ptBR } from "./i18n/messages.pt-BR.ts";
import { hrefOf, parseRoute } from "./router.ts";
import { makeWords } from "./words.ts";

const now = new Date(2026, 11, 25, 15, 30).getTime();
const pt = makeWords("pt-BR", ptBR, () => now);
const eng = makeWords("en", en, () => now);
/** The spaces between a number and its unit do not break. Here they are common ones, to read the test. */
const plain = (text: string) => text.replace(/\u00a0/g, " ");

describe("words", () => {
  it("say sizes and durations as the screens do", () => {
    expect([0, 999, 27e6, 2.14e9, 41e9].map((size) => plain(pt.size(size)))).toEqual([
      "0 B",
      "999 B",
      "27 MB",
      "2,1 GB",
      "41 GB",
    ]);
    expect([38_000, 95_000, 24 * 60_000, 72 * 60_000, 125 * 60_000].map((ms) => plain(pt.duration(ms)))).toEqual([
      "38 s",
      "1 min 35 s",
      "24 min",
      "1 h 12 min",
      "2 h 05 min",
    ]);
    expect(plain(pt.duration(59.7 * 60_000))).toBe("1 h 00 min");
    expect(pt.duration(null)).toBe("Desconhecida");
  });
  it("say today, yesterday and then the date", () => {
    expect(pt.when(new Date(2026, 11, 25, 0, 5).getTime())).toBe("Hoje, 00:05");
    expect(pt.when(new Date(2026, 11, 24, 23, 59).getTime())).toBe("Ontem, 23:59");
    expect(pt.when(new Date(2026, 10, 3, 9).getTime())).toBe("3 nov. 2026");
    expect(eng.when(new Date(2026, 10, 3, 9).getTime())).toBe("Nov 3, 2026");
  });
  it("count in each language", () => {
    expect([0, 1, 14].map((n) => pt.count(n, ptBR.counts.media))).toEqual(["0 mídias", "1 mídia", "14 mídias"]);
    expect([0, 1, 1400].map((n) => eng.count(n, en.counts.projects))).toEqual([
      "0 projects",
      "1 project",
      "1,400 projects",
    ]);
    expect(pt.language("ja")).toBe("Japonês");
    expect(pt.language("not a code")).toBe("not a code");
  });
});

describe("folders", () => {
  const folder = (id: string, parent: string | null) => ({ id, parent, name: id });
  it("come in the order of the tree", () => {
    const all = [folder("b", null), folder("a2", "a"), folder("a", null), folder("a1", "a"), folder("a11", "a1")];
    expect(tree(all).map(({ id, depth }) => `${id}${depth}`)).toEqual(["a0", "a11", "a112", "a21", "b0"]);
  });
  it("in a circle do not hang the screen", () => {
    expect(tree([folder("a", "b"), folder("b", "a")])).toEqual([]);
  });
});

describe("addresses", () => {
  it("go and come back", () => {
    for (const place of [
      { page: "home" },
      { page: "projects" },
      { page: "import" },
      { page: "import", project: "x" },
      { page: "project", project: "x" },
      { page: "project-settings", project: "x" },
      { page: "settings", section: "privacy" },
    ] as const) {
      expect(parseRoute(hrefOf(place, { tag: "1" }).slice(1))).toMatchObject(place);
    }
    expect(parseRoute("/nowhere").page).toBe("home");
  });
});
