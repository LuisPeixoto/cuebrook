import type { Cue, ReviewState, Word } from "../src";
/** Sample content: the same words as in the approved screens. */
const T0 = 14 * 60_000;
export const at = (s: number) => T0 + s * 1000;
const w = (start: number, end: number, text: string): Word[] => {
  const p = text.split(" ");
  return p.map((t, i) => ({
    text: t.replace("*", ""),
    start: at(start + ((end - start) * i) / p.length),
    confidence: t.includes("*") ? 0.52 : 0.96,
  }));
};
export interface Seg {
  id: string;
  start: number;
  end: number;
  speaker: string;
  tone: number;
  words: Word[];
  pt: string;
  state: ReviewState;
}
const s = (start: number, end: number, tone: 1 | 2, text: string, pt: string, state: ReviewState): Seg => ({
  id: String(start),
  start: at(start),
  end: at(end),
  tone,
  speaker: tone === 1 ? "Marina" : "Tomás",
  words: w(start, end, text),
  pt,
  state,
});
export const segments: Seg[] = [
  s(
    24,
    27.4,
    1,
    "When did you first notice the water rising?",
    "Quando você percebeu que a água estava subindo?",
    "approved",
  ),
  s(28, 31.9, 2, "The spring before the bridge closed.", "Na primavera antes de fecharem a ponte.", "approved"),
  s(
    32.48,
    35.32,
    2,
    "The river does not wait for the city to decide.",
    "O rio não espera a cidade decidir.",
    "pending",
  ),
  s(36, 37.9, 1, "And who was making the decisions?", "E quem tomava as decisões?", "reviewed"),
  s(
    39,
    43.4,
    2,
    "Nobody wanted to sign their name. The comporta* was sluiced* twice.",
    "Ninguém queria assinar embaixo. A represa foi aberta duas vezes.",
    "outdated",
  ),
  s(45, 46.6, 1, "So the water decided.", "Então a água decidiu.", "reviewed"),
  s(
    48,
    52.1,
    2,
    "The water, and three men in a room with no windows.",
    "A água e três homens em uma sala sem janelas.",
    "pending",
  ),
];
export const cues: Cue[] = segments.map((x) => ({
  id: x.id,
  start: x.start,
  end: x.end,
  label: x.words.map((y) => y.text).join(" "),
}));
export const peaks = Array.from(
  { length: 220 },
  (_, i) => 0.05 + Math.abs(Math.sin(i * 0.37) * Math.sin(i * 0.11 + 1) * Math.cos(i * 0.053 + 1)) * 0.95,
);
export const captions = [
  { n: 212, start: at(32.48), end: at(35.32), text: "O rio não espera\na cidade decidir." },
  { n: 215, start: at(41.34), end: at(43), text: "A comporta foi aberta\nduas vezes." },
  { n: 216, start: at(45.2), end: at(46.7), text: "Então a água decidiu." },
];
