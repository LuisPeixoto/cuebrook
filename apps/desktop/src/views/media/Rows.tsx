import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";

/** Rows drawn beyond each edge of the window, so scrolling never shows an empty place. */
const EXTRA = 12;

/**
 * A list that draws only what is on screen. A recording of four hours has thousands of passages, and each word is a button. The height
 * of a row is known after it was drawn once; until then it is a guess.
 */
export function Rows<T>(props: {
  items: T[];
  keyOf: (item: T) => string;
  guess?: number;
  /** The row to keep in sight. */ active?: string;
  children: (item: T, index: number) => ReactNode;
}) {
  const { items, keyOf, guess = 58, active, children } = props;
  const box = useRef<HTMLDivElement>(null);
  const heights = useRef(new Map<string, number>());
  const [measured, setMeasured] = useState(0);
  const [range, setRange] = useState<[number, number]>([0, 40]);

  const tops = useMemo(() => {
    void measured;
    const list = [0];
    items.forEach((item, at) => list.push(list[at] + (heights.current.get(keyOf(item)) ?? guess)));
    return list;
    // The function that names a row does not change what it says.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [items, measured, guess]);

  const place = useRef(tops);
  useEffect(() => {
    place.current = tops;
  });
  useEffect(() => {
    const scroller = box.current?.closest<HTMLElement>("[data-scroll], main");
    if (!scroller || !box.current) return;
    const look = () => {
      const list = place.current;
      const from = scroller.getBoundingClientRect().top - box.current!.getBoundingClientRect().top;
      const first = find(list, from);
      const last = find(list, from + scroller.clientHeight);
      const next: [number, number] = [Math.max(0, first - EXTRA), Math.min(list.length - 1, last + EXTRA)];
      setRange((now) => (now[0] === next[0] && now[1] === next[1] ? now : next));
    };
    look();
    scroller.addEventListener("scroll", look, { passive: true });
    const sizes = new ResizeObserver(look);
    sizes.observe(scroller);
    return () => {
      scroller.removeEventListener("scroll", look);
      sizes.disconnect();
    };
  }, [tops]);

  // What was drawn says its real height, and the rows after it move.
  useLayoutEffect(() => {
    let changed = false;
    for (const row of box.current?.querySelectorAll<HTMLElement>(":scope > [data-row]") ?? []) {
      const [key, height] = [row.dataset.row!, row.getBoundingClientRect().height];
      if (Math.abs((heights.current.get(key) ?? 0) - height) > 0.5) {
        heights.current.set(key, height);
        changed = true;
      }
    }
    if (changed) setMeasured((count) => count + 1);
  });

  useEffect(() => {
    if (!active) return;
    const row = box.current?.querySelector(`[data-row="${CSS.escape(active)}"]`);
    if (row) {
      // It gives a promise in newer systems, and an effect can only give back a function.
      void row.scrollIntoView({ block: "nearest" });
      return;
    }
    const at = items.findIndex((item) => keyOf(item) === active);
    const scroller = box.current?.closest<HTMLElement>("[data-scroll], main");
    if (at < 0 || !scroller || !box.current) return;
    const start = box.current.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
    scroller.scrollTop = start + place.current[at] - scroller.clientHeight / 3;
    // Only another row is a reason to move the page.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [active]);

  const [first, last] = [Math.min(range[0], items.length), Math.min(range[1], items.length)];
  return (
    <div ref={box} style={{ paddingTop: tops[first], paddingBottom: tops[items.length] - tops[last] }}>
      {items.slice(first, last).map((item, at) => (
        <div key={keyOf(item)} data-row={keyOf(item)}>
          {children(item, first + at)}
        </div>
      ))}
    </div>
  );
}

/** The row that has this height, by halves. */
function find(tops: number[], at: number): number {
  let [low, high] = [0, tops.length - 1];
  while (low < high) {
    const middle = (low + high + 1) >> 1;
    if (tops[middle] <= at) low = middle;
    else high = middle - 1;
  }
  return low;
}
