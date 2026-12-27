import type { ReactNode } from "react";
import type { SpeakerTone } from "./core";
import { formatTime, SpeakerName } from "./media";

export interface RecordingBarProps {
  /** "Recording", or "Paused". */ label: string;
  /** In milliseconds. */ time: number;
  title: string;
  /** What is happening with what was said: "Saved on the disk". */ hint?: string;
  paused?: boolean;
}
/** While something is recorded this is always in sight, and it never looks like anything else. */
export function RecordingBar({ label, time, title, hint, paused }: RecordingBarProps) {
  return (
    <div className="cb-recording" role="status" aria-live="off">
      <i className={paused ? "is-paused" : undefined} aria-hidden="true" />
      <strong>{label}</strong>
      <strong>{formatTime(time)}</strong>
      <span>{title}</span>
      {hint && <small>{hint}</small>}
    </div>
  );
}

export interface RecordingBadgeProps {
  label: string;
  time: number;
  href: string;
  paused?: boolean;
}
/** The same, small, for the top of every other screen. It goes back to the recording. */
export function RecordingBadge({ label, time, href, paused }: RecordingBadgeProps) {
  return (
    <a className="cb-recording cb-recording--badge" href={href}>
      <i className={paused ? "is-paused" : undefined} aria-hidden="true" />
      <strong>{label}</strong>
      <strong>{formatTime(time)}</strong>
    </a>
  );
}

export interface LiveRowProps {
  time: number;
  speaker?: string;
  tone?: SpeakerTone;
  text?: string;
  translation?: string;
  /** It is still being said, and can change. */ pending?: boolean;
}
/** A sentence of a live text, with its translation below. */
export function LiveRow({ time, speaker, tone = 1, text, translation, pending }: LiveRowProps) {
  return (
    <div className={pending ? "cb-live is-pending" : "cb-live"}>
      <time>{formatTime(time)}</time>
      <span>{speaker && <SpeakerName tone={tone}>{speaker}</SpeakerName>}</span>
      <div>
        {text && <p>{text}</p>}
        {translation && <p className={text ? "cb-live__other" : undefined}>{translation}</p>}
      </div>
    </div>
  );
}

export interface FloatingCaptionProps {
  label: string;
  time: number;
  paused?: boolean;
  /** Buttons for the size, the languages and the place. */ controls: ReactNode;
  /** The smaller line, above. */ above?: string;
  text: string;
  size: "small" | "medium" | "large";
}
/** Captions over any other app. The colours are the ones of captions, in both themes. */
export function FloatingCaption({ label, time, paused, controls, above, text, size }: FloatingCaptionProps) {
  return (
    <section className={`cb-floating cb-floating--${size}`} aria-label={label}>
      <div className="cb-floating__bar">
        <i className={paused ? "is-paused" : undefined} aria-hidden="true" />
        <strong>
          {label} {formatTime(time)}
        </strong>
        <span>{controls}</span>
      </div>
      <div aria-live="polite">
        {above && <p className="cb-floating__above">{above}</p>}
        <p className="cb-floating__text">{text}</p>
      </div>
    </section>
  );
}
