import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { problemOf, type Library, type LibraryEvent, type Problem } from "./library.ts";

interface Desk {
  library: Library;
  /** Runs something the user asked for, and shows the problem when it does not work. Says whether it worked. */
  run: <T>(work: () => Promise<T>) => Promise<T | undefined>;
  problem: Problem | null;
  clear: () => void;
  live: Live;
}
/** What changes many times in a second, and is never read from the library. */
export interface Live {
  tasks: Record<string, { done: number; total: number; /** Of sound for each second. */ speed: number | null }>;
  models: Record<string, number>;
}
const Context = createContext<Desk | null>(null);

export function LibraryProvider({ library, children }: { library: Library; children: ReactNode }) {
  const [problem, setProblem] = useState<Problem | null>(null);
  const run = useCallback(async <T,>(work: () => Promise<T>) => {
    try {
      const answer = await work();
      setProblem(null);
      return answer;
    } catch (error) {
      setProblem(problemOf(error));
      return undefined;
    }
  }, []);
  const clear = useCallback(() => setProblem(null), []);
  const live = useLive(library);
  return <Context value={{ library, run, problem, clear, live }}>{children}</Context>;
}

function useLive(library: Library): Live {
  const [live, setLive] = useState<Live>({ tasks: {}, models: {} });
  /** Where and when each task was first seen, to measure how fast it goes. */
  const first = useRef<Record<string, { done: number; at: number }>>({});
  useEffect(
    () =>
      library.listen((event) => {
        if (event.kind === "arriving")
          setLive((now) => ({ ...now, models: { ...now.models, [event.model]: event.bytes } }));
        if (event.kind === "models") setLive((now) => ({ ...now, models: {} }));
        if (event.kind === "tasks") first.current = {};
        if (event.kind !== "transcribing") return;
        const { task, done, total } = event;
        const start = (first.current[task] ??= { done, at: performance.now() });
        const seconds = (performance.now() - start.at) / 1000;
        // Before some seconds have passed, the number would jump more than it says.
        const speed = seconds > 3 && done > start.done ? (done - start.done) / 1000 / seconds : null;
        setLive((now) => ({ ...now, tasks: { ...now.tasks, [task]: { done, total, speed } } }));
      }),
    [library],
  );
  return live;
}

export function useDesk(): Desk {
  const desk = useContext(Context);
  if (!desk) throw new Error("There is no library here.");
  return desk;
}

export function useLibraryEvent(hear: (event: LibraryEvent) => void) {
  const { library } = useDesk();
  const latest = useRef(hear);
  useEffect(() => {
    latest.current = hear;
  });
  useEffect(() => library.listen((event) => latest.current(event)), [library]);
}

/** Reads something and reads it again each time the core says it changed. An old answer never replaces a newer one. */
export function useRead<T>(read: (library: Library) => Promise<T>, key: string, ...on: LibraryEvent["kind"][]) {
  const { library } = useDesk();
  const [state, setState] = useState<{ key: string; value?: T; problem?: Problem }>({ key });
  const turn = useRef(0);
  const latest = useRef(read);
  useEffect(() => {
    latest.current = read;
  });
  const again = useCallback(() => {
    const mine = ++turn.current;
    latest.current(library).then(
      (value) => mine === turn.current && setState({ key, value }),
      (error) => mine === turn.current && setState({ key, problem: problemOf(error) }),
    );
  }, [library, key]);
  useEffect(again, [again]);
  // Passages can arrive many in a second. One reading each time, and never two closer than this.
  const waiting = useRef<ReturnType<typeof setTimeout>>(undefined);
  const last = useRef(0);
  useEffect(() => () => clearTimeout(waiting.current), [again]);
  useLibraryEvent((event) => {
    if (!(on.length ? on : ["library"]).includes(event.kind)) return;
    clearTimeout(waiting.current);
    const wait = event.kind === "passage" ? Math.max(0, last.current + 700 - performance.now()) : 0;
    waiting.current = setTimeout(() => {
      last.current = performance.now();
      again();
    }, wait);
  });
  // What belongs to another project or folder is not shown while the new one is being read.
  const mine = state.key === key ? state : { key };
  return { value: mine.value, problem: mine.problem, again };
}
