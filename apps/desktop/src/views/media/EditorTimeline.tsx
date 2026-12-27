import { CueTrack, fill, Segmented, Slider, Timeline, Waveform, type Cue } from "@cuebrook/ui";
import { useContext, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Foot } from "../../lib/desk-settings.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import { speeds, useSpot, type Sound } from "../../lib/sound.ts";
import { useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";

export interface Track {
  id: string;
  label: string;
  cues: Cue[];
  tone: number;
  active?: string;
}
const [CLOSEST, BARS] = [5_000, 220];
/** The slider goes by steps that look the same: each one is the same share more, from five seconds to the whole file. */
export const windowOf = (zoom: number, duration: number) =>
  Math.min(duration, CLOSEST * Math.pow(Math.max(1, duration / CLOSEST), 1 - zoom / 100));

/** The sound of the file in the foot of the window: what plays, how fast, and where each passage and word is. */
export function EditorTimeline(props: {
  sound: Sound;
  duration: number;
  tracks: Track[];
  onPick: (track: string, cue: string) => void;
  onStep: (direction: -1 | 1) => void;
  end?: React.ReactNode;
}) {
  const { sound, duration, tracks, onPick, onStep, end } = props;
  const text = useText();
  const t = text.editor;
  const words = useWords();
  const foot = useContext(Foot);
  const at = useSpot(sound, (spot) => spot.at);
  const playing = useSpot(sound, (spot) => spot.playing);
  const [speed, setSpeed] = useState(sound.speed);
  const [zoom, setZoom] = useState(() =>
    Math.round(100 - (100 * Math.log(6)) / Math.log(Math.max(6.1, duration / CLOSEST))),
  );
  const length = Math.max(1_000, windowOf(zoom, duration));
  const [start, setStart] = useState(() => at - length / 3);
  // The window turns like a page when the sound gets near its edge. Following it all the time would shake every bar.
  const inside = at >= start && at <= start + length * 0.94;
  useEffect(() => {
    if (!inside) setStart(at - length * 0.12);
    // Only leaving the window is a reason to turn it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [inside, length]);
  const from = Math.round(Math.min(Math.max(0, start), Math.max(0, duration - length)));
  const to = Math.round(Math.min(duration, from + length));
  const wave = useRead(
    (library) => library.readWaveform(sound.media, from, to, BARS),
    `${sound.media} ${from} ${to}`,
    "library",
  );
  // The bars that were there stay until the new ones come, so the foot does not blink.
  const last = useRef<number[]>([]);
  const peaks = wave.value?.length ? wave.value.map(([low, high]) => Math.max(-low, high) / 127) : last.current;
  useEffect(() => {
    last.current = peaks;
  });
  if (!foot) return null;
  return createPortal(
    <Timeline
      from={from}
      to={to}
      position={at}
      playing={playing}
      onPlay={() => sound.toggle()}
      onStep={onStep}
      controls={
        <>
          <Segmented
            label={t.speed}
            value={String(speed)}
            onChange={(value) => {
              setSpeed(Number(value));
              sound.setSpeed(Number(value));
            }}
            options={speeds.map((value) => ({
              value: String(value),
              label: fill(t.speedValue, { value: words.number(value, 2) }),
            }))}
          />
          <span className="zoom end">
            <Slider
              label={t.zoom}
              min={0}
              max={100}
              step={5}
              value={zoom}
              onChange={setZoom}
              format={(value) => fill(t.zoomValue, { time: words.duration(windowOf(value, duration)) })}
            />
          </span>
          {end}
        </>
      }
      rows={[
        {
          id: "audio",
          label: t.audio,
          content: peaks.length ? (
            <Waveform
              label={t.audio}
              peaks={peaks}
              position={(at - from) / (to - from)}
              duration={(to - from) / 1000}
              onSeek={(place) => sound.seek(from + place * (to - from))}
            />
          ) : (
            <span className="quiet text-small">{wave.value === null ? t.noWave : ""}</span>
          ),
        },
        ...tracks.map((track) => ({
          id: track.id,
          label: track.label,
          content: (
            <CueTrack
              label={track.label}
              cues={track.cues}
              from={from}
              to={to}
              tone={track.tone}
              active={track.active}
              onPick={(cue) => onPick(track.id, cue)}
            />
          ),
        })),
      ]}
    />,
    foot,
  );
}
