export interface Piece {
  text: string;
  kind: "same" | "out" | "in";
}

/** Above this, two texts are shown as one that left and one that entered: comparing them would stop the screen. */
const MOST = 1_500;

/** What changed between two texts, by words. */
export function diff(before: string, after: string): Piece[] {
  const [a, b] = [before.match(/\s+|[^\s]+/g) ?? [], after.match(/\s+|[^\s]+/g) ?? []];
  if (a.length > MOST || b.length > MOST) {
    return [
      { text: before, kind: "out" },
      { text: after, kind: "in" },
    ];
  }
  const width = b.length + 1;
  // How many words are the same from here to the end.
  const best = new Uint16Array((a.length + 1) * width);
  for (let i = a.length - 1; i >= 0; i -= 1)
    for (let j = b.length - 1; j >= 0; j -= 1)
      best[i * width + j] =
        a[i] === b[j]
          ? best[(i + 1) * width + j + 1] + 1
          : Math.max(best[(i + 1) * width + j], best[i * width + j + 1]);
  const pieces: Piece[] = [];
  const add = (text: string, kind: Piece["kind"]) => {
    const last = pieces.at(-1);
    if (last?.kind === kind) last.text += text;
    else pieces.push({ text, kind });
  };
  let [i, j] = [0, 0];
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) {
      add(a[i], "same");
      i += 1;
      j += 1;
    } else if (j >= b.length || (i < a.length && best[(i + 1) * width + j] >= best[i * width + j + 1])) {
      add(a[i], "out");
      i += 1;
    } else {
      add(b[j], "in");
      j += 1;
    }
  }
  return pieces;
}
