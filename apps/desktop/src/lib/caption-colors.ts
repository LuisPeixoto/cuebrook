/** The colours that go in a video. They are of the subtitles and not of the app, so they are the same in every theme. */
import palette from "./caption-colors.json" with { type: "json" };

export const captionColors: Record<"colors" | "grounds" | "lights", { value: string; name: string }[]> = palette;
