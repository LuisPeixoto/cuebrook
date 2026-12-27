import { formatTime } from "@cuebrook/ui";
import { expect, it } from "vitest";
import { parseTime } from "./time.ts";

it("reads the times that people write, and refuses the rest", () => {
  expect(parseTime("00:14:32,480")).toBe(872_480);
  expect(parseTime("14:32.5")).toBe(872_500);
  expect(parseTime("90")).toBe(90_000);
  expect(parseTime("1:02")).toBe(62_000);
  for (const wrong of ["", "a", "00:61:00", "1:75", "-3", "1:2:3:4", "00:00:01,2345"])
    expect(parseTime(wrong)).toBeNull();
  for (const at of [0, 1, 999, 3_599_999, 7_384_052]) expect(parseTime(formatTime(at, true))).toBe(at);
});
