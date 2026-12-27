import type { TimeMap, Treatment } from "./library.ts";

export const nothing: Treatment = {
  noise: null,
  reverb: false,
  stems: null,
  silence: null,
  loudness: null,
  gain: null,
  equalizer: null,
  speed: null,
  pitch: null,
  channels: "keep",
  cuts: [],
  plugin: null,
};
/** The middle of each band, in hertz. The core has the same ones. */
export const bands = [60, 200, 500, 1000, 3000, 8000, 14000];

export type Ready = "outdoor" | "room" | "music" | "podcast" | "broadcast";
/** Where to begin. Each one is only a set of choices, and all of them can be changed. */
export const presets: Record<Ready, Treatment> = {
  outdoor: { ...nothing, noise: 55, loudness: -16, equalizer: [-6, -1, 0, 1, 2, 1, 0], channels: "mono" },
  room: { ...nothing, noise: 40, reverb: true, loudness: -16, equalizer: [-3, -2, 0, 0, 2, 0, 0] },
  music: { ...nothing, stems: { voice: 0, rest: null }, loudness: -16 },
  podcast: { ...nothing, noise: 30, silence: { over: 1500, rest: 300 }, loudness: -16 },
  broadcast: { ...nothing, loudness: -23 },
};

/** The same choices, whatever was cut by hand. */
export const sameAs = (one: Treatment, other: Treatment) =>
  JSON.stringify({ ...one, cuts: [] }) === JSON.stringify({ ...other, cuts: [] });

/** From a moment of the treated sound to the one of the original. */
export function toOriginal(map: TimeMap, time: number) {
  const at = (time * map.speed) / 1000;
  const piece = map.pieces.findLast((one) => one.at <= at);
  return piece ? Math.min(piece.to, piece.from + at - piece.at) : 0;
}

/** From a moment of the original to the one of the treated sound. What was removed is where the next piece begins. */
export function toTreated(map: TimeMap, time: number) {
  const piece = map.pieces.find((one) => one.to > time);
  const last = map.pieces.at(-1);
  const at = piece ? piece.at + Math.max(0, time - piece.from) : last ? last.at + last.to - last.from : 0;
  return (at * 1000) / map.speed;
}

/** What is left out of the original, between the pieces. */
export function removedOf(map: TimeMap, duration: number): [number, number][] {
  const edges = [0, ...map.pieces.flatMap((one) => [one.from, one.to]), duration];
  const out: [number, number][] = [];
  for (let at = 0; at < edges.length; at += 2) if (edges[at + 1] > edges[at]) out.push([edges[at], edges[at + 1]]);
  return out;
}

/** How many silences leave, and how much time goes with them. */
export function silencesOver(silences: [number, number][], over: number, rest: number) {
  const long = silences.filter(([from, to]) => to - from >= over);
  return { count: long.length, time: long.reduce((sum, [from, to]) => sum + to - from - rest, 0) };
}
