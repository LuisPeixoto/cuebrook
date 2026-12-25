import { expect, test } from "vitest";
import { csv } from "./csv.ts";

test("a name never becomes a formula, and never breaks a row", () => {
  expect(
    csv([
      ["a", 2],
      ["=1+1", 'say "yes", then\nno'],
      ["-x", -3],
    ]),
  ).toBe(`a,2\r\n'=1+1,"say ""yes"", then\nno"\r\n'-x,-3\r\n`);
});
