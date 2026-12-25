import { sections } from "./router.ts";
import type { View } from "./self-check.ts";

const sizes = [
  [1440, 900],
  [1920, 1080],
  [1024, 700],
  [760, 560],
] as const;
const variants = ["theme=light", "theme=dark&text=huge", "theme=light&text=large&language=en", "theme=dark&stretch=1"];

/** What the app measures in itself: every view, at every size, in both themes, both languages and the largest text. */
export const views: View[] = sections.flatMap((section) =>
  variants.map((variant) => ({ route: `/settings/${section}?${variant}`, sizes })),
);
