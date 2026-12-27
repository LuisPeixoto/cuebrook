import type {
  AnalysisView,
  Category,
  ContextView,
  CrossView,
  Fix,
  Glossary,
  LayerView,
  Library,
  Mind,
  NearView,
  Segment,
  Speaker,
  Speech,
  Suggestion,
} from "./library.ts";
import { sampleMedia, sampleProject, sampleText } from "./sample-ids.ts";

interface Place {
  empty: boolean;
  id: () => string;
  changed: <T>(value: T) => T;
  segments: (layer: string) => Segment[];
  write: (layer: string, segment: string, text: string) => void;
  speakers: () => Speaker[];
  layers: () => Pick<LayerView, "id" | "kind">[];
  add: (glossary: Glossary) => void;
}
type Part = Pick<
  Library,
  | "reviewText"
  | "readReview"
  | "judgeSuggestions"
  | "studyText"
  | "readAnalysis"
  | "readContext"
  | "useName"
  | "keepName"
  | "readIdioms"
  | "crossReview"
  | "readCross"
  | "readUneven"
  | "readReadyGlossary"
  | "addReadyGlossary"
  | "findMeaning"
  | "readIndex"
  | "updateIndex"
  | "readThemes"
  | "readSearches"
  | "saveSearch"
  | "removeSearch"
>;

/** What the drawings show of a text that was understood, over the interview of the examples. */
export function sampleContext(place: Place): Part {
  const { empty, id, changed, segments, write, speakers, layers } = place;
  const mind: Mind = { model: "gemma-4-e4b", service: null };
  const engine = mind.model;
  const main = () => segments(sampleText);
  let suggestions: Suggestion[] | null = null;
  const review = () => {
    if (suggestions) return suggestions;
    const list = main();
    if (empty || !list.length) return (suggestions = []);
    /** The text of the examples is right, so the mistake is only in the suggestion. */
    const one = (at: number, fix: Fix, after: string, from: string, detail = ""): Suggestion[] => {
      const segment = list[at];
      const place = segment.text.indexOf(after);
      if (place < 0) return [];
      const parts = [
        { text: segment.text.slice(0, place), after: null },
        { text: from, after },
        { text: segment.text.slice(place + after.length), after: null },
      ].filter((part) => part.text || part.after !== null);
      return [
        {
          id: id(),
          segment: segment.id,
          fix,
          before: segment.text,
          detail,
          verdict: "open",
          from: segment.from,
          to: segment.to,
          parts,
        },
      ];
    };
    const paragraph: Suggestion = {
      ...one(6, "paragraph", "", "")[0],
      detail: "2400",
      parts: [{ text: list[6].text, after: null }],
    };
    return (suggestions = [
      ...one(4, "word", "floodgate", "comporta"),
      paragraph,
      ...one(7, "punctuation", "eighty-seven", "eighty seven"),
      ...one(1, "grammar", "closed", "close"),
    ].filter((item) => item.id));
  };
  let kept: string[] = [];
  let searches = empty ? [] : ["ordem sem assinatura", "sino da escola", "Ponte Velha antes de 1987"];
  let ready: string | null = null;
  const analysis = (): AnalysisView | null => {
    const list = main();
    if (!list.length) return null;
    const link = (at: number, text: string) => ({ text, segment: list[at].id, from: list[at].from });
    const made = { engine, language: "pt-BR", old: false };
    const end = list.at(-1)!.to;
    const chapter = (at: number, next: number, title: string, about: string) => ({
      title,
      about,
      segment: list[at].id,
      from: list[at].from,
      to: list[next]?.from ?? end,
    });
    return {
      layer: sampleText,
      language: "en",
      summary: {
        ...made,
        facts: [
          link(1, "Tomás Reis conta que percebeu a água na primavera, antes de fecharem a ponte."),
          link(4, "Segundo ele, ninguém queria assinar a ordem, e a comporta foi aberta duas vezes."),
          link(6, "Ele diz que três homens decidiram em uma sala sem janelas."),
          link(7, "Tomás afirma ter os nomes deles desde 1987."),
          link(9, "Ele se recusa a dizer os nomes diante da câmera enquanto a irmã morar lá."),
        ],
        short: [1, 2],
        medium: [0, 1, 2],
        titles: ["Três homens e uma comporta", "O rio não espera a cidade decidir", "Os nomes que Tomás guarda"],
        chapters: [
          chapter(0, 3, "A água sobe", "Primavera, ponte, primeiros sinais"),
          chapter(3, 7, "A noite das comportas", "Quem decidiu e quem soube"),
          chapter(7, 99, "O que ficou", "Nomes, medo e silêncio"),
        ],
        quotes: [list[2].id, list[6].id, list[7].id],
        topics: [
          ["water", 3],
          ["city", 2],
          ["names", 2],
        ],
      },
      minutes: {
        ...made,
        decisions: [],
        next: [link(9, "Tomás vai falar com a irmã antes da próxima conversa.")],
      },
      pairs: [
        { question: list[0].id, answer: list[1].id },
        { question: list[3].id, answer: list[4].id },
        { question: list[8].id, answer: list[9].id },
      ],
      lines: list.map(({ id, from, to, speaker, text, note }) => ({ segment: id, from, to, speaker, text, note })),
    };
  };
  const context = (): ContextView | null => {
    const list = main();
    if (!list.length) return null;
    const speech: (Speech | null)[] = [
      "question",
      "answer",
      "comment",
      "question",
      "answer",
      "comment",
      "narration",
      "narration",
      "question",
      "answer",
    ];
    const names: [string, Category, number, string | null][] = [
      ["floodgate", "other", 1, "Rio e represa"],
      ["bridge", "place", 1, null],
      ["city", "institution", 1, null],
    ];
    const cut = (text: string) => {
      const found = names.find(([name]) => text.includes(name));
      if (!found) return [{ text, category: null }];
      const at = text.indexOf(found[0]);
      return [
        { text: text.slice(0, at), category: null },
        { text: found[0], category: found[1] },
        { text: text.slice(at + found[0].length), category: null },
      ].filter((bit) => bit.text);
    };
    return {
      layer: sampleText,
      language: "en",
      names: names.map(([name, category, times, glossary]) => ({ name, category, times, glossary, office: null })),
      lines: list.map((one, at) => ({
        segment: one.id,
        from: one.from,
        speech: speech[at % speech.length],
        bits: cut(one.text),
      })),
      doubts: kept.includes("Elena Barga")
        ? []
        : [
            {
              heard: "Elena Barga",
              name: "Elena Varga",
              glossary: "Geopolítica geral",
              segments: [list[5].id, list[6].id, list[7].id],
              from: list[5].from,
              to: list[5].to,
            },
          ],
      engine,
      old: false,
    };
  };
  return {
    reviewText: async () => changed(id()),
    readReview: async (layer) => ({
      suggestions: structuredClone(layer === sampleText ? review() : []),
      asked: empty ? null : { fixes: ["grammar", "punctuation", "word", "name", "incomplete", "paragraph"], mind },
      before: {},
    }),
    async judgeSuggestions(layer, ids, verdict) {
      for (const one of review().filter((item) => ids.includes(item.id))) {
        one.verdict = verdict;
        const text = one.parts.map((part) => (verdict === "accepted" ? (part.after ?? part.text) : part.text)).join("");
        write(layer, one.segment, text);
      }
      return changed(0);
    },
    studyText: async () => changed(id()),
    readAnalysis: async (media) => (media === sampleMedia ? analysis() : null),
    readContext: async (media) => (media === sampleMedia ? context() : null),
    async useName(_layer, heard) {
      kept = [...kept, heard];
      return changed(3);
    },
    async keepName(_layer, heard) {
      kept = [...kept, heard];
      return changed(undefined);
    },
    readIdioms: async (layer) => {
      const list = main();
      if (!list.length || !segments(layer).length) return null;
      return [
        {
          segment: list[4].id,
          said: "sign their name",
          literal: "assinar o nome",
          meaning: "Assumir a responsabilidade.",
        },
      ];
    },
    crossReview: async () => changed(id()),
    async readCross(layer): Promise<CrossView | null> {
      const list = segments(layer);
      if (!list.length || layers().find((one) => one.id === layer)?.kind !== "translation") return null;
      return {
        second: engine,
        third: "openai",
        lines: Object.fromEntries(
          list.map((one, at) => [
            one.id,
            at === 4
              ? {
                  text: one.text,
                  better: one.text.replace("represa", "comporta"),
                  writing: 0,
                  grade: "middle" as const,
                  note: "“represa” no lugar de “comporta”",
                  betterGrade: "high" as const,
                }
              : { text: one.text, better: null, writing: 0, grade: "high" as const, note: "", betterGrade: null },
          ]),
        ),
      };
    },
    readUneven: async () => [
      {
        word: "dam",
        ways: [
          ["represa", 21],
          ["barragem", 4],
        ],
      },
      {
        word: "town hall",
        ways: [
          ["prefeitura", 9],
          ["câmara", 2],
        ],
      },
    ],
    readReadyGlossary: async () => ({ terms: 951, made: "2026-12-27", there: ready }),
    async addReadyGlossary(name) {
      ready = id();
      const official = {
        id: id(),
        text: "Elena Varga",
        rule: "keep" as const,
        translations: {},
        wrong: [],
        note: "",
        category: "official" as const,
        office: {
          title: { "pt-BR": "Ministra das Águas", en: "Minister of Water" },
          since: "2025-03-14",
          checked: "2026-08-20",
          source: "Diário oficial, edição 212",
        },
      };
      place.add({ id: ready, name, projects: [], terms: [official] });
      return changed(ready);
    },
    async findMeaning() {
      const list = main();
      const near = (at: number, near: NearView["near"]): NearView => ({
        layer: sampleText,
        segment: list[at].id,
        from: list[at].from,
        to: list[at].to,
        text: list[at].text,
        speaker: speakers()[1]?.id ?? null,
        language: "en",
        reviewed: list[at].reviewed,
        media: sampleMedia,
        mediaName: "Entrevista 04, Tomás Reis",
        project: sampleProject,
        projectName: "Documentário do rio",
        near,
      });
      return list.length ? [near(4, "very"), near(6, "near"), near(7, "related")] : [];
    },
    readIndex: async () => (empty ? { texts: 0, ready: 0, bytes: 0 } : { texts: 12, ready: 9, bytes: 4_200_000 }),
    updateIndex: async () => changed([id()]),
    readThemes: async () =>
      empty
        ? []
        : [
            ["rio", 61 * 3_600_000],
            ["porto", 34 * 3_600_000],
            ["escola", 27 * 3_600_000],
          ],
    readSearches: async () => searches,
    async saveSearch(text) {
      searches = [text, ...searches.filter((one) => one !== text)];
      return changed(undefined);
    },
    async removeSearch(text) {
      searches = searches.filter((one) => one !== text);
      return changed(undefined);
    },
  };
}
