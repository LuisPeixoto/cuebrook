import { expect, test } from "vitest";
import { nothing, presets, removedOf, sameAs, silencesOver, toOriginal, toTreated } from "./treatment.ts";

const map = {
  pieces: [
    { from: 0, to: 2000, at: 0 },
    { from: 5000, to: 9000, at: 2000 },
  ],
  speed: 1250,
};

test("a moment goes to the treated sound and comes back", () => {
  for (const time of [0, 1500, 5000, 7300, 8999]) expect(toOriginal(map, toTreated(map, time))).toBeCloseTo(time, 3);
  expect(toTreated(map, 3000)).toBe(toTreated(map, 5000));
  expect(toTreated(map, 99_000)).toBe(4800);
  expect(removedOf(map, 10_000)).toEqual([
    [2000, 5000],
    [9000, 10_000],
  ]);
  expect(toOriginal({ pieces: [], speed: 1000 }, 5)).toBe(0);
});

test("only the long silences leave, and each one leaves some air", () => {
  const silences: [number, number][] = [
    [0, 900],
    [2000, 5000],
    [8000, 9600],
  ];
  expect(silencesOver(silences, 1500, 300)).toEqual({ count: 2, time: 4000 });
});

test("a preset is known whatever was cut by hand", () => {
  expect(sameAs({ ...presets.room, cuts: [[1, 2]] }, presets.room)).toBe(true);
  expect(sameAs(nothing, presets.room)).toBe(false);
});
