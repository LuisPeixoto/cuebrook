import { VideoStage } from "@cuebrook/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { useText } from "../../lib/i18n/index.tsx";
import type { Drawn, Media, Style } from "../../lib/library.ts";
import { useSpot, type Sound, type Spot } from "../../lib/sound.ts";
import { useDesk } from "../../lib/use-library.tsx";

/** Pictures in a second of the light preview, as the core makes them. */
const FRAMES = 12;
/** The picture and the sound come from two places. Farther than this from each other, the picture jumps to where the sound is. */
const DRIFT = 0.12;
export type Ratio = "16 / 9" | "9 / 16" | "1 / 1";
const shapes: Record<Ratio, [number, number]> = { "16 / 9": [16, 9], "9 / 16": [9, 16], "1 / 1": [1, 1] };

export interface Overlay {
  /** The subtitles, or a text in the place of them. */ layer?: string;
  beside?: string | null;
  sample?: { text: string; language: string };
  /** One that was not saved yet. */ style?: Style;
  /** Changes when the subtitles do, so the picture is drawn again. */ version?: unknown;
}

/**
 * The video of a file, that follows the sound, with the subtitles over it as the final video has them. What the window of the system
 * cannot play is shown by the light preview.
 */
export function Film(props: { media: Media; sound: Sound; overlay?: Overlay; ratio?: Ratio; safe?: boolean }) {
  const { media, sound, overlay, ratio = "16 / 9", safe } = props;
  const text = useText().captions;
  const { library } = useDesk();
  const video = useRef<HTMLVideoElement>(null);
  const [light, setLight] = useState(() => !library.playsFilms());
  const address = media.probe.video ? library.filmAddress(media.id) : null;
  const playing = useSpot(sound, (spot) => spot.playing);

  useEffect(() => {
    const film = video.current;
    if (!film) return;
    const follow = () => {
      const { at, playing } = sound.now();
      const place = at / 1000;
      if (film.playbackRate !== sound.speed) film.playbackRate = sound.speed;
      if (Math.abs(film.currentTime - place) > (playing ? DRIFT : 0.02) && !film.seeking) film.currentTime = place;
      if (playing && film.paused) void film.play().catch(() => {});
      if (!playing && !film.paused) film.pause();
    };
    follow();
    const stop = sound.hear(follow);
    return () => void stop();
  }, [sound, address, light]);

  const frame = useSpot(
    sound,
    useCallback((spot: Spot) => (light ? Math.floor((spot.at * FRAMES) / 1000) : 0), [light]),
  );
  return (
    <VideoStage ratio={ratio}>
      {address && !light && (
        <video
          ref={video}
          src={address}
          muted
          playsInline
          preload="auto"
          aria-label={media.name}
          onError={() => setLight(true)}
          // Sound that the system knows and a picture that it does not: it plays, and shows nothing.
          onLoadedMetadata={(event) => event.currentTarget.videoWidth === 0 && setLight(true)}
        />
      )}
      {address && light && <LightFrame media={media} frame={frame} />}
      {overlay && <Drawing overlay={overlay} sound={sound} ratio={ratio} moving={playing} />}
      {safe && <i className="safe" aria-hidden="true" />}
      {address && light && <small className="film-note">{text.light}</small>}
    </VideoStage>
  );
}

/** The next picture is only shown when it is whole, so the stage never blinks. */
function LightFrame({ media, frame }: { media: Media; frame: number }) {
  const { library } = useDesk();
  const [shown, setShown] = useState<string>();
  const busy = useRef(false);
  const wanted = useRef(frame);
  useEffect(() => {
    wanted.current = frame;
    if (busy.current) return;
    let gone = false;
    const load = () => {
      const asked = wanted.current;
      const picture = new Image();
      busy.current = true;
      const next = () => {
        busy.current = false;
        if (!gone && wanted.current !== asked) load();
      };
      picture.onload = () => {
        if (!gone) setShown(picture.src);
        next();
      };
      picture.onerror = next;
      picture.src = library.frameAddress(media.id, (asked * 1000) / FRAMES + 1) ?? "";
    };
    load();
    return () => {
      gone = true;
      busy.current = false;
    };
  }, [library, media.id, frame]);
  return shown ? <img src={shown} alt="" /> : null;
}

/** The subtitle of the moment. The core draws it, and one picture is asked at a time. */
function Drawing({ overlay, sound, ratio, moving }: { overlay: Overlay; sound: Sound; ratio: Ratio; moving: boolean }) {
  const { library } = useDesk();
  const box = useRef<HTMLDivElement>(null);
  const [picture, setPicture] = useState<{ drawn: Drawn; width: number; height: number } | null>(null);
  const { layer, beside = null, sample, style, version } = overlay;
  const what = JSON.stringify([layer, beside, sample, style, ratio, version]);
  useEffect(() => {
    let [gone, busy, again] = [false, false, false];
    const draw = async () => {
      if (busy) return void (again = true);
      busy = true;
      again = false;
      const wide = Math.min(1280, Math.round((box.current?.clientWidth ?? 640) * devicePixelRatio)) || 640;
      const [across, down] = shapes[ratio];
      const [width, height] = [wide, Math.round((wide * down) / across)];
      const { at } = sound.now();
      const drawn = await (
        layer
          ? library.drawCaption(layer, beside, style ?? null, at, width, height)
          : library.drawSample(sample!.text, sample!.language, style!, at, width, height)
      ).catch(() => null);
      busy = false;
      if (gone) return;
      setPicture(drawn && { drawn, width, height });
      if (again) void draw();
    };
    void draw();
    const stop = sound.hear(() => void draw());
    const sizes = new ResizeObserver(() => void draw());
    if (box.current) sizes.observe(box.current);
    return () => {
      gone = true;
      stop();
      sizes.disconnect();
    };
    // Everything that changes the drawing is in one text.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [library, sound, what]);
  const part = (value: number, of: number) => `${(value / of) * 100}%`;
  return (
    <div ref={box} className="overlay" data-moving={moving || undefined}>
      {picture && (
        <img
          src={picture.drawn.image}
          alt=""
          style={{
            left: part(picture.drawn.x, picture.width),
            top: part(picture.drawn.y, picture.height),
            width: part(picture.drawn.width, picture.width),
          }}
        />
      )}
    </div>
  );
}
