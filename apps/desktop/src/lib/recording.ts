import { useEffect, useRef, useState } from "react";
import type { LiveLine, RecordingView } from "./library.ts";
import { useDesk, useLibraryEvent } from "./use-library.tsx";

/** How the recording is now. Null is that there is none, and undefined that it was not asked yet. */
export type Session = (RecordingView & { all: LiveLine[] }) | null | undefined;

/** Translations come some moments after their sentences, so the last ones are always read again. */
const AGAIN = 12;

/** The recording as it happens. Only the new sentences come each time, so hours of them cost nothing. */
export function useRecording(): Session {
  const { library } = useDesk();
  const [session, setSession] = useState<Session>(undefined);
  const lines = useRef<LiveLine[]>([]);
  const reading = useRef(false);
  const asked = useRef(false);
  const read = async () => {
    // What arrives while it is being read is read once more after it, and not one by one.
    if (reading.current) return void (asked.current = true);
    reading.current = true;
    const from = Math.max(0, lines.current.length - AGAIN);
    try {
      const view = await library.readRecording(from);
      if (!view || view.count < lines.current.length) lines.current = [];
      if (view && from <= view.count) lines.current = [...lines.current.slice(0, from), ...view.lines];
      setSession(view && { ...view, all: lines.current });
    } catch {
      setSession(null);
    }
    reading.current = false;
    if (asked.current) {
      asked.current = false;
      void read();
    }
  };
  const first = useRef(read);
  useEffect(() => void first.current(), []);
  useLibraryEvent((event) => {
    if (event.kind === "recording" || event.kind === "said") void read();
  });
  return session;
}

/** A name for who speaks, until a person gives a better one. */
export const personOf = (name: string, who: number | null) => (who === null ? undefined : `${name} ${who + 1}`);

/** The loudest channel of a source, from −60 to 0. */
export const levelOf = (levels: number[] | undefined) =>
  Math.max(-60, Math.min(0, ...[Math.max(...(levels ?? [-60]))]));
