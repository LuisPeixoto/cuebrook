import { fill } from "@cuebrook/ui";
import type { Messages } from "./i18n/index.tsx";
import type { AudioTrack, Media, Probe } from "./library.ts";
import type { Words } from "./words.ts";

const names: Record<string, string> = { hevc: "HEVC", h264: "H.264", mpeg4: "MPEG-4", mpeg2video: "MPEG-2" };
const codec = (name: string) => names[name] ?? name.toUpperCase();
export const formatName = (format: string) => (format === "webm" ? "WebM" : format.toUpperCase());

/** "48 kHz", "44,1 kHz". */
const rate = (track: AudioTrack, words: Words) => `${words.number(track.sampleRate / 1000, 1)} kHz`;
export function channels(track: AudioTrack, text: Messages): string {
  if (track.channels > 2) return fill(text.media.channels, { count: track.channels });
  return track.channels === 2 ? text.media.stereo : text.media.mono;
}

/** What the import table says of the format: "MP4, H.264, 41 GB". */
export function formatLine(format: string, probe: Probe, size: number, text: Messages, words: Words): string {
  const bits = probe.audio[0]?.bits;
  const detail = probe.video ? codec(probe.video.codec) : bits ? fill(text.media.bits, { count: bits }) : null;
  return [formatName(format), detail, words.size(size)].filter(Boolean).join(", ");
}

/** What the import table says of the sound: "48 kHz, 2 faixas de áudio". */
export function soundLine(probe: Probe, text: Messages, words: Words): string {
  const [first] = probe.audio;
  if (!first) return text.importing.noAudio;
  const more =
    probe.audio.length > 1 ? words.count(probe.audio.length, text.counts.shortTracks) : channels(first, text);
  return `${rate(first, words)}, ${more}`;
}

/** The line under the name of a media: "MP4, 3840 × 2160, 2 faixas de áudio". */
export function mediaLine(media: Media, text: Messages, words: Words): string {
  const { video, audio } = media.probe;
  const parts = [formatName(media.format)];
  if (video) parts.push(`${video.width} × ${video.height}`);
  if (audio.length > 1) parts.push(words.count(audio.length, text.counts.tracks));
  else if (!video && audio[0]) {
    parts.push(rate(audio[0], words));
    if (audio[0].bits) parts.push(fill(text.media.bits, { count: audio[0].bits }));
  }
  return parts.join(", ");
}

export const trackName = (track: AudioTrack, index: number, text: Messages) =>
  track.title
    ? fill(text.importing.trackNamed, { number: index + 1, title: track.title })
    : fill(text.importing.track, { number: index + 1 });

export const trackLine = (track: AudioTrack, text: Messages, words: Words) =>
  [channels(track, text), rate(track, words), track.language && words.language(track.language)]
    .filter(Boolean)
    .join(", ");
