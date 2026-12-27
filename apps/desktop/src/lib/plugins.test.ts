import { expect, test } from "vitest";
import { fileName, isNewer } from "./plugins.ts";

test("versions are compared as numbers", () => {
  expect(isNewer("1.10.0", "1.9.0")).toBe(true);
  expect(isNewer("1.9.0", "1.10.0")).toBe(false);
  expect(isNewer("1.4.0", "1.4.0")).toBe(false);
  expect(isNewer("2.0.0", "1.99.99")).toBe(true);
});

test("a model that a plugin brought is shown by its own name", () => {
  expect(fileName("brought:com.example.radio/radio.bin")).toBe("radio.bin");
  expect(fileName("rádio AM.bin")).toBe("rádio AM.bin");
});
