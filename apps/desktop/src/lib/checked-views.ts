import { sections } from "./router.ts";
import { sampleDone, sampleEmptyProject, sampleMedia, sampleProject, sampleRunning } from "./sample-ids.ts";
import type { View } from "./self-check.ts";

const [wide, normal, small, smallest] = [
  [1920, 1080],
  [1440, 900],
  [1024, 700],
  [760, 560],
] as const;
/** Each look at two sizes. Together they have every size, both themes, both languages, long sentences and the largest text. */
const looks: [string, View["sizes"]][] = [
  ["theme=light", [normal, smallest]],
  ["theme=dark&text=huge", [normal, smallest]],
  ["theme=light&text=large&language=en", [wide, small]],
  ["theme=dark&stretch=1", [small, smallest]],
];

/** Every page of the app, with the example library. The browser tests open the same ones. */
export const pages = [
  "/welcome",
  "/welcome?step=2",
  "/welcome?step=3",
  "/home",
  "/home?empty=1",
  "/home?trouble=library-damaged",
  "/projects",
  "/projects?shelf=bin",
  `/project/${sampleProject}`,
  `/project/${sampleEmptyProject}`,
  `/project/${sampleProject}/settings`,
  `/project/${sampleProject}/import`,
  "/import",
  "/import?empty=1",
  "/models",
  "/models?empty=1",
  "/models/benchmark",
  "/models/benchmark?empty=1",
  "/models/whisper-base",
  "/models/whisper-large-v3-turbo-q5",
  "/history",
  "/history?empty=1",
  "/notices",
  "/notices?empty=1",
  "/record",
  "/record?empty=1",
  "/live",
  "/live?recording=1",
  `/live/${sampleMedia}`,
  "/glossaries",
  "/glossaries?empty=1",
  "/subtitles",
  "/subtitles?empty=1",
  `/media/${sampleMedia}/audio`,
  `/media/${sampleMedia}/transcript`,
  `/media/${sampleMedia}/results`,
  `/media/${sampleMedia}/translation`,
  `/media/${sampleMedia}/speakers`,
  `/media/${sampleMedia}/find?q=the`,
  `/media/${sampleMedia}/changes`,
  `/media/${sampleMedia}/export`,
  `/media/${sampleMedia}/captions`,
  `/media/${sampleMedia}/style`,
  `/media/${sampleMedia}/check`,
  `/media/${sampleMedia}/video`,
  `/media/${sampleMedia}/dubbing`,
  "/library?q=river",
  "/library",
  "/backup",
  "/backup?empty=1",
  `/media/${sampleMedia}/languages`,
  `/media/${sampleMedia}/compare`,
  `/media/${sampleMedia}/translate`,
  "/providers",
  "/providers?empty=1",
  "/settings/performance?empty=1",
  "/tasks",
  "/tasks?empty=1",
  `/transcribe?project=${sampleProject}`,
  "/transcribe?empty=1",
  `/task/${sampleRunning}`,
  `/task/${sampleDone}`,
  ...sections.map((section) => `/settings/${section}`),
];
export const withQuery = (page: string, query: string) => `${page}${page.includes("?") ? "&" : "?"}${query}`;

/** What the app measures in itself. */
export const views: View[] = pages.flatMap((page) =>
  looks.map(([query, sizes]) => ({ route: withQuery(page, query), sizes })),
);
