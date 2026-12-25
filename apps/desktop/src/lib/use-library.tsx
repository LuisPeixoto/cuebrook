import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { problemOf, type Library, type LibraryEvent, type Problem } from "./library.ts";

interface Desk {
  library: Library;
  /** Runs something the user asked for, and shows the problem when it does not work. Says whether it worked. */
  run: <T>(work: () => Promise<T>) => Promise<T | undefined>;
  problem: Problem | null;
  clear: () => void;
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
  return <Context value={{ library, run, problem, clear }}>{children}</Context>;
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
export function useRead<T>(read: (library: Library) => Promise<T>, key: string, on: "library" | "import" = "library") {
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
  useLibraryEvent((event) => event.kind === on && again());
  // What belongs to another project or folder is not shown while the new one is being read.
  const mine = state.key === key ? state : { key };
  return { value: mine.value, problem: mine.problem, again };
}
