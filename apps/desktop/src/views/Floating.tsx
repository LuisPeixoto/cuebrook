import { FloatingCaption } from "@cuebrook/ui";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { useText } from "../lib/i18n/index.tsx";
import { useRecording } from "../lib/recording.ts";
import { useDesk } from "../lib/use-library.tsx";

const sizes = ["small", "medium", "large"] as const;
const views = ["both", "translation", "original"] as const;
/** Two lines are what someone reads while looking at another thing. */
const LETTERS = 160;

/** The end of a text, from the start of a word. */
const tail = (text: string) => {
  if (text.length <= LETTERS) return text;
  const end = text.slice(-LETTERS);
  return end.slice(end.indexOf(" ") + 1);
};

/** The captions over the other apps: a window of its own, that shows the same session. */
export function Floating() {
  const text = useText();
  const t = text.live;
  const { library, run } = useDesk();
  const session = useRecording();
  const [size, setSize] = useState(1);
  const [view, setView] = useState<(typeof views)[number]>("both");
  const box = useRef<HTMLDivElement>(null);
  const over = session === null;
  // Without a recording there is nothing to show, and a window that shows nothing is only in the way.
  useEffect(() => {
    if (over) void library.closeCaptions().catch(() => {});
  }, [over, library]);
  const high = useRef(0);
  useEffect(() => {
    const height = box.current?.firstElementChild?.scrollHeight ?? 0;
    if (height && Math.abs(height - high.current) > 4) {
      high.current = height;
      void library.fitCaptions(height).catch(() => {});
    }
  });
  if (!session) return null;
  const translated = !!session.live?.to;
  const last = session.all.at(-1);
  const done = session.all.findLast((line) => line.translation);
  // With the two languages, both are of the same sentence.
  const original = tail((view === "both" && done ? done : (session.now ?? last))?.text.trim() ?? "");
  const translation = tail(done?.translation?.trim() ?? "");
  const shows = translated ? view : "original";
  const nudge = (event: KeyboardEvent) => {
    const step = event.shiftKey ? 60 : 12;
    const move = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[event.key];
    if (!move) return;
    event.preventDefault();
    void library.nudgeCaptions(move[0], move[1]).catch(() => {});
  };
  return (
    <div ref={box}>
      <FloatingCaption
        label={session.beat.paused ? text.record.paused : text.record.recording}
        time={session.beat.at}
        paused={session.beat.paused}
        size={sizes[size]}
        above={shows === "both" && translation ? original : undefined}
        text={(shows === "original" ? original : translation || original) || t.listening}
        controls={
          <>
            <button type="button" aria-label={t.smaller} disabled={size === 0} onClick={() => setSize(size - 1)}>
              A−
            </button>
            <button
              type="button"
              aria-label={t.larger}
              disabled={size === sizes.length - 1}
              onClick={() => setSize(size + 1)}
            >
              A+
            </button>
            {translated && (
              <button type="button" onClick={() => setView(views[(views.indexOf(view) + 1) % views.length])}>
                {t.shows[view]}
              </button>
            )}
            <button
              type="button"
              title={t.moveHint}
              onPointerDown={() => void library.dragCaptions().catch(() => {})}
              onKeyDown={nudge}
            >
              {t.move}
            </button>
            <button type="button" onClick={() => run(() => library.showMain())}>
              {t.backToApp}
            </button>
            <button type="button" onClick={() => run(() => library.closeCaptions())}>
              {t.closeWindow}
            </button>
          </>
        }
      />
    </div>
  );
}
