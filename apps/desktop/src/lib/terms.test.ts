import { expect, test } from "vitest";
import { groupOf, isDue } from "./terms.ts";

const office = (checked: string) => ({ office: { title: {}, since: "2025-01-01", checked, source: "" } });

test("an office asks to be checked again after ninety days", () => {
  const now = Date.parse("2026-12-27");
  expect(isDue(office("2026-12-01"), now)).toBe(false);
  expect(isDue(office("2026-09-28"), now)).toBe(false);
  expect(isDue(office("2026-09-27"), now)).toBe(true);
  expect(isDue(office(""), now)).toBe(true);
  expect(isDue({ office: null }, now)).toBe(false);
});

test("every term has a group", () => {
  expect(groupOf({ category: "diplomacy" })).toBe("military");
  expect(groupOf({ category: null })).toBe("none");
  expect(groupOf({})).toBe("none");
});
