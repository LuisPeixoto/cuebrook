import { expect, it } from "vitest";
import { hearCore, type LibraryEvent } from "./library.ts";

it("a screen hears an event that comes right after it asks", async () => {
  const names = new Map<string, (event: { payload: never }) => void>();
  const listen = await hearCore(async (name, hear) => {
    // The core takes a moment to know that someone listens. What it says before that is lost.
    await new Promise((done) => setTimeout(done, 5));
    names.set(name, hear);
  });
  const heard: LibraryEvent[] = [];
  const stop = listen((event) => heard.push(event));
  names.get("cuebrook")!({ payload: { kind: "import" } as never });
  names.get("cuebrook-drag")!({ payload: true as never });
  expect(heard).toEqual([{ kind: "import" }, { kind: "over", over: true }]);
  stop();
  names.get("cuebrook")!({ payload: { kind: "import" } as never });
  expect(heard).toHaveLength(2);
});
