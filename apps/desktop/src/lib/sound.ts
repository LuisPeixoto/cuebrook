import { useCallback, useEffect, useMemo, useRef, useSyncExternalStore } from "react";
import type { Library, SoundCopy } from "./library.ts";
import { useDesk } from "./use-library.tsx";

export interface Spot {
  at: number;
  playing: boolean;
}
const original: SoundCopy = { of: "original" };
const keyOf = (copy: SoundCopy) => (copy.of === "dub" ? `dub ${copy.layer}` : copy.of);
export const speeds = [0.75, 1, 1.25, 1.5, 2];

/**
 * The sound of a file. Where it is changes many times in a second, so it lives outside of the screens: only who shows the moment is
 * drawn again.
 */
export class Sound {
  private spot: Spot = { at: 0, playing: false };
  private ears = new Set<() => void>();
  speed = 1;

  constructor(
    private library: Library,
    readonly media: string,
    private fail: (work: () => Promise<unknown>) => unknown,
    readonly copy: SoundCopy = original,
  ) {}

  hear = (tell: () => void) => {
    this.ears.add(tell);
    return () => this.ears.delete(tell);
  };
  now = () => this.spot;
  set(spot: Spot) {
    if (spot.at === this.spot.at && spot.playing === this.spot.playing) return;
    this.spot = spot;
    this.ears.forEach((tell) => tell());
  }

  play(from = this.spot.at, until: number | null = null) {
    this.set({ at: from, playing: true });
    this.fail(() => this.library.playSound(this.media, from, until, this.speed, this.copy));
  }
  pause() {
    this.fail(() => this.library.pauseSound());
  }
  toggle() {
    if (this.spot.playing) this.pause();
    else this.play();
  }
  /** Goes to a moment, and goes on playing only when it was. */
  seek(at: number) {
    const from = Math.max(0, at);
    if (this.spot.playing) this.play(from);
    else this.set({ at: from, playing: false });
  }
  setSpeed(speed: number) {
    this.speed = speed;
    if (this.spot.playing) this.play();
  }
}

export function useSound(media: string, start = 0, copy: SoundCopy = original): Sound {
  // The same choice written again is not another sound.
  const key = keyOf(copy);
  const { library, run } = useDesk();
  const first = useRef(start);
  const latest = useRef(copy);
  latest.current = copy;
  /** The last thing that was asked. What worked takes the notice of a problem away, so a new problem waits for it. */
  const asked = useRef<Promise<unknown>>(Promise.resolve());
  const sound = useMemo(() => {
    const made = new Sound(
      library,
      media,
      (work) =>
        (asked.current = run(async () => (await work(), true)).then((done) => {
          if (!done) made.set({ ...made.now(), playing: false });
        })),
      latest.current,
    );
    made.set({ at: first.current, playing: false });
    return made;
  }, [library, media, run, key]);
  useEffect(() => {
    const stop = library.listen((event) => {
      if (event.kind !== "sound" || event.media !== media) return;
      // There is one player: when the other sound begins, this one stopped.
      if (keyOf(event.copy) === key) sound.set({ at: event.at, playing: event.playing });
      else sound.set({ ...sound.now(), playing: false });
      if (event.silent) void asked.current.then(() => run(() => Promise.reject({ code: "no-device" })));
    });
    // Who leaves the screen does not go on hearing it.
    return () => {
      stop();
      if (sound.now().playing) void library.pauseSound().catch(() => {});
    };
  }, [library, media, sound, key, run]);
  return sound;
}

/** Something about where the sound is. The screen is drawn again only when the answer changes. */
export function useSpot<T extends string | number | boolean | undefined>(sound: Sound, read: (spot: Spot) => T): T {
  const get = useCallback(() => read(sound.now()), [sound, read]);
  return useSyncExternalStore(sound.hear, get);
}
