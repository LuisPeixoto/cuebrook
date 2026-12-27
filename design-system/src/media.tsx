import type { IconName } from "./icons";
import {
  useRef,
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  type PointerEvent,
  type ReactNode,
} from "react";
import { cx, Icon, IconButton, speakerVar, type SpeakerTone } from "./core";
import { fill, useUiText } from "./text";

/** Time in whole milliseconds, as everywhere in the project. */
export type Ms = number;
export function formatTime(ms: Ms, precise = false) {
  const p = (n: number, l = 2) => String(n).padStart(l, "0");
  const s = Math.floor(ms / 1000);
  return `${p(Math.floor(s / 3600))}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}${precise ? `,${p(Math.floor(ms % 1000), 3)}` : ""}`;
}
/** Characters per second. A line break counts as a space. */
export const readingSpeed = (text: string, duration: Ms) =>
  Math.round([...text.replace(/\n/g, " ")].length / (duration / 1000));

export interface SpeakerNameProps {
  tone: SpeakerTone;
  children: string;
}
export function SpeakerName({ tone, children }: SpeakerNameProps) {
  return (
    <span className="cb-speaker" style={{ color: speakerVar(tone) }}>
      {children}
    </span>
  );
}

export interface WaveformProps {
  label: string;
  /** Peaks from 0 to 1. */ peaks: number[];
  /** From 0 to 1. */ position?: number;
  /** In seconds. The arrow keys move two of them. */ duration?: number;
  onSeek?: (position: number) => void;
  height?: number;
  muted?: boolean;
  /** A stretch that was chosen, from 0 to 1. */ selection?: [number, number] | null;
  /** Dragging chooses a stretch, and so do the arrow keys with Shift. A click takes it away. */
  onSelect?: (selection: [number, number] | null) => void;
}
export function Waveform({
  label,
  peaks,
  position = 0,
  duration = 60,
  onSeek,
  height = 60,
  muted,
  selection,
  onSelect,
}: WaveformProps) {
  const start = useRef<number | null>(null);
  const w = 100 / peaks.length;
  const step = 2 / duration;
  const inside = (p: number) => Math.min(1, Math.max(0, p));
  const at = (e: PointerEvent | MouseEvent) => {
    const r = e.currentTarget.getBoundingClientRect();
    return inside((e.clientX - r.left) / r.width);
  };
  const key = (e: KeyboardEvent) => {
    const d = { ArrowLeft: -step, ArrowRight: step }[e.key];
    if (e.key === "Escape" && selection) onSelect?.(null);
    if (!d) return;
    e.preventDefault();
    if (e.shiftKey && onSelect) {
      // The side that is not where the sound is stays, and the other one goes with the key.
      const [from, to] = selection ?? [position, position];
      const fixed = Math.abs(position - from) > Math.abs(position - to) ? from : to;
      const next = inside(position + d);
      onSelect(fixed === next ? null : [Math.min(fixed, next), Math.max(fixed, next)]);
    }
    onSeek?.(inside(position + d));
  };
  const drag = onSelect && {
    onPointerDown: (e: PointerEvent) => {
      if (e.button !== 0) return;
      start.current = at(e);
      e.currentTarget.setPointerCapture(e.pointerId);
    },
    onPointerMove: (e: PointerEvent) => {
      if (start.current === null) return;
      const now = at(e);
      // A hand that shakes is not a choice.
      if (Math.abs(now - start.current) * e.currentTarget.clientWidth > 4)
        onSelect([Math.min(start.current, now), Math.max(start.current, now)]);
    },
    onPointerUp: (e: PointerEvent) => {
      if (start.current === null) return;
      const moved = Math.abs(at(e) - start.current) * e.currentTarget.clientWidth > 4;
      start.current = null;
      if (!moved) {
        onSelect(null);
        onSeek?.(at(e));
      }
    },
    onPointerCancel: () => (start.current = null),
  };
  const seek = onSeek && {
    role: "slider",
    tabIndex: 0,
    "aria-valuemin": 0,
    "aria-valuemax": Math.round(duration),
    "aria-valuenow": Math.round(position * duration),
    "aria-valuetext": formatTime(position * duration * 1000),
    onKeyDown: key,
    ...(drag ?? { onClick: (e: MouseEvent) => onSeek(at(e)) }),
  };
  return (
    <div className={cx("cb-wave", muted && "cb-wave--muted")} aria-label={label} role="img" {...seek}>
      <svg viewBox={`0 0 100 ${height}`} height={height} preserveAspectRatio="none" aria-hidden="true">
        {selection && (
          <rect
            className="cb-wave__chosen"
            x={selection[0] * 100}
            y={0}
            width={(selection[1] - selection[0]) * 100}
            height={height}
          />
        )}
        {peaks.map((p, i) => {
          const h = Math.max(2, p * height);
          return (
            <rect
              key={i}
              x={i * w}
              y={(height - h) / 2}
              width={w * 0.55}
              height={h}
              className={i / peaks.length < position ? "is-played" : undefined}
            />
          );
        })}
      </svg>
    </div>
  );
}

export interface SpanTrackProps {
  label: string;
  spans?: [Ms, Ms][];
  from: Ms;
  to: Ms;
  tone?: "positive" | "neutral" | "warning";
  /** A waveform in the place of the spans, so both have the same moments in the same line. */ children?: ReactNode;
}
/** Where something happens along a sound: speech, silence, noise. It is only to be looked at. */
export function SpanTrack({ label, spans = [], from, to, tone = "neutral", children }: SpanTrackProps) {
  const x = (t: Ms) => ((Math.min(to, Math.max(from, t)) - from) / (to - from)) * 100;
  return (
    <div className={`cb-spans cb-spans--${tone}`}>
      {children ? <strong>{label}</strong> : <span>{label}</span>}
      {children ?? (
        <div aria-hidden="true">
          {spans
            .filter(([start, end]) => end > from && start < to)
            .map(([start, end]) => (
              <i key={start} style={{ left: `${x(start)}%`, width: `${x(end) - x(start)}%` }} />
            ))}
        </div>
      )}
    </div>
  );
}

export interface Cue {
  id: string;
  start: Ms;
  end: Ms;
  label: string;
}
export interface CueTrackProps {
  label: string;
  cues: Cue[];
  from: Ms;
  to: Ms;
  tone?: SpeakerTone;
  active?: string;
  onPick?: (id: string) => void;
}
export function CueTrack({ label, cues, from, to, tone = 1, active, onPick }: CueTrackProps) {
  const x = (t: Ms) => ((Math.min(to, Math.max(from, t)) - from) / (to - from)) * 100;
  return (
    <div className="cb-track" role="group" aria-label={label} style={{ color: speakerVar(tone) }}>
      {cues
        .filter((c) => c.end > from && c.start < to)
        .map((c) => (
          <button
            key={c.id}
            type="button"
            aria-label={`${formatTime(c.start)}, ${c.label}`}
            title={c.label}
            aria-current={c.id === active || undefined}
            style={{ left: `${x(c.start)}%`, width: `${x(c.end) - x(c.start)}%` }}
            onClick={() => onPick?.(c.id)}
          />
        ))}
    </div>
  );
}

export interface TimelineProps {
  from: Ms;
  to: Ms;
  position: Ms;
  playing: boolean;
  onPlay: () => void;
  onStep?: (dir: -1 | 1) => void;
  /** Speed, zoom and other controls. */ controls?: ReactNode;
  rows: { id: string; label: string; content: ReactNode }[];
}
export function Timeline({ from, to, position, playing, onPlay, onStep, controls, rows }: TimelineProps) {
  const text = useUiText();
  const p = (position - from) / (to - from);
  const marks = 7;
  return (
    <section className="cb-timeline" aria-label={text.timeline}>
      <div className="cb-row">
        <IconButton icon="prev" label={text.previous} onClick={() => onStep?.(-1)} />
        <IconButton
          icon={playing ? "pause" : "play"}
          label={playing ? text.pause : text.play}
          filled
          onClick={onPlay}
        />
        <IconButton icon="next" label={text.next} onClick={() => onStep?.(1)} />
        {controls}
      </div>
      <div className="cb-timeline__rows">
        <strong>{formatTime(position)}</strong>
        <div className="cb-timeline__ruler" aria-hidden="true">
          {Array.from({ length: marks }, (_, i) => (
            <span key={i}>{formatTime(from + ((to - from) * i) / marks)}</span>
          ))}
        </div>
        {rows.map((r) => (
          <div key={r.id} className="cb-timeline__row">
            <span>{r.label}</span>
            <div>{r.content}</div>
          </div>
        ))}
        {p >= 0 && p <= 1 && (
          <i className="cb-timeline__head" style={{ "--p": p } as CSSProperties} aria-hidden="true" />
        )}
      </div>
    </section>
  );
}

export interface RowListProps {
  label: string;
  children: ReactNode;
}
/** Holds `SegmentRow` or `CueRow` in a list with no space between the rows. */
export function RowList({ label, children }: RowListProps) {
  return (
    <div className="cb-rows" role="group" aria-label={label}>
      {children}
    </div>
  );
}

export type ReviewState = "pending" | "reviewed" | "approved" | "outdated";
export interface Word {
  text: string;
  /** Start of the word, to play from there. */ start: Ms;
  /** From 0 to 1. Below 0.8 the word is marked as uncertain. */ confidence?: number;
}
export interface SegmentRowProps {
  start: Ms;
  speaker: string;
  tone: SpeakerTone;
  words: Word[];
  state: ReviewState;
  selected?: boolean;
  /** Playback position, to highlight the current word. */ position?: Ms;
  /** The translation, side by side. */ translation?: ReactNode;
  /** The languages of both texts, for the letters and for the direction. */ lang?: string;
  translationLang?: string;
  /** The field that takes the place of the text while a person writes. */ editing?: ReactNode;
  /** Marks, notes and warnings under the text. */ extra?: ReactNode;
  /** Chosen together with others, for one action over all of them. */ picked?: boolean;
  onSelect?: (event: MouseEvent) => void;
  onWord?: (start: Ms, index: number) => void;
  /** To write: two clicks on the text. */ onWrite?: () => void;
  onMenu?: (at: { x: number; y: number }) => void;
}
export function SegmentRow({
  start,
  speaker,
  tone,
  words,
  state,
  selected,
  position,
  translation,
  lang,
  translationLang,
  editing,
  extra,
  picked,
  onSelect,
  onWord,
  onWrite,
  onMenu,
}: SegmentRowProps) {
  const text = useUiText();
  const now = selected && position !== undefined ? words.reduce((a, w, i) => (w.start <= position ? i : a), -1) : -1;
  return (
    <div
      className={cx(
        "cb-segment",
        translation !== undefined && "cb-segment--two",
        selected && "is-selected",
        picked && "is-picked",
      )}
      aria-current={selected || undefined}
      onClick={onSelect}
      onDoubleClick={onWrite}
      onContextMenu={
        onMenu &&
        ((e) => {
          if ((e.target as HTMLElement).closest("textarea")) return;
          e.preventDefault();
          onMenu({ x: e.clientX, y: e.clientY });
        })
      }
    >
      <time>{formatTime(start)}</time>
      <SpeakerName tone={tone}>{speaker}</SpeakerName>
      <div className="cb-segment__text">
        {editing ?? (
          <p className="text-transcript" lang={lang} dir="auto">
            {words.map((w, i) => {
              const low = (w.confidence ?? 1) < 0.8;
              return (
                <span key={i}>
                  <button
                    type="button"
                    className={cx(i === now && "is-now", low && "is-uncertain")}
                    title={low ? text.uncertainWord : undefined}
                    onClick={(e) => {
                      // With one of these keys the click chooses rows, as anywhere else in the row.
                      if (!onWord || e.shiftKey || e.metaKey || e.ctrlKey) return;
                      e.stopPropagation();
                      onWord(w.start, i);
                    }}
                  >
                    {w.text}
                  </button>{" "}
                </span>
              );
            })}
          </p>
        )}
        {translation === undefined && extra}
      </div>
      {translation !== undefined && (
        <div className="cb-segment__text">
          {typeof translation === "string" ? (
            <p className="text-transcript" lang={translationLang} dir="auto">
              {translation}
            </p>
          ) : (
            translation
          )}
          {extra}
        </div>
      )}
      <span className={cx("cb-review", `cb-review--${state}`)}>
        {state === "approved" && <Icon name="lock" size={13} />}
        {text.review[state]}
      </span>
    </div>
  );
}

export interface RowHeadProps {
  /** Time, speaker, text, the text beside when there is one, and state. */ labels: string[];
}
/** The names of the columns, over the rows of passages. */
export function RowHead({ labels }: RowHeadProps) {
  return (
    <div className={cx("cb-segment", "cb-segment--head", labels.length === 5 && "cb-segment--two")}>
      {labels.map((label) => (
        <span key={label}>{label}</span>
      ))}
    </div>
  );
}

export interface FoundRowProps {
  start: Ms;
  speaker?: string;
  tone?: SpeakerTone;
  /** The text, cut where the search is. */ pieces: { text: string; hit: boolean }[];
  /** What would enter in the place of each one. */ replacement?: string;
  checked?: boolean;
  onCheck?: (on: boolean) => void;
  /** Name of the box, read aloud. */ checkLabel?: string;
  /** Where it is: the file and the project. */ place?: ReactNode;
  actions?: ReactNode;
}
/** A passage that has what was searched, with what would leave and what would enter. */
export function FoundRow(props: FoundRowProps) {
  const { start, speaker, tone = 1, pieces, replacement, checked, onCheck, checkLabel, place, actions } = props;
  return (
    <div className="cb-found">
      {onCheck && (
        <label className="cb-found__check">
          <input
            type="checkbox"
            checked={!!checked}
            aria-label={checkLabel}
            onChange={(e) => onCheck(e.target.checked)}
          />
          <span aria-hidden="true">
            <Icon name="check" size={13} />
          </span>
        </label>
      )}
      <time>{formatTime(start)}</time>
      {speaker !== undefined && <SpeakerName tone={tone}>{speaker}</SpeakerName>}
      <div className="cb-found__text">
        <p dir="auto">
          {pieces.map((piece, i) =>
            !piece.hit ? (
              <span key={i}>{piece.text}</span>
            ) : replacement ? (
              <TextChange key={i} before={piece.text} after={replacement} />
            ) : (
              <mark key={i}>{piece.text}</mark>
            ),
          )}
        </p>
        {place}
      </div>
      {actions && <div className="cb-row">{actions}</div>}
    </div>
  );
}

export interface CueRowProps {
  index: number;
  start: Ms;
  end: Ms;
  text: string;
  /** Limit of characters per second. */ limit?: number;
  selected?: boolean;
  onSelect?: () => void;
}
export function CueRow({ index, start, end, text, limit = 17, selected, onSelect }: CueRowProps) {
  const words = useUiText();
  const cps = readingSpeed(text, end - start);
  const fast = cps > limit;
  return (
    <button
      type="button"
      className={cx("cb-cue", selected && "is-selected")}
      aria-pressed={!!selected}
      onClick={onSelect}
    >
      <span>{index}</span>
      <span className="cb-cue__time">
        {formatTime(start, true)}
        <br />
        {formatTime(end, true)}
      </span>
      <span className="cb-cue__text">{text}</span>
      <span className={fast ? "cb-cue__fast" : "cb-cue__ok"} title={fill(words.readingSpeed, { value: cps, limit })}>
        {fast && <Icon name="warn" size={13} label={words.tooFast} />}
        {cps}
      </span>
    </button>
  );
}

export interface VideoStageProps {
  /** The video element. */ children: ReactNode;
  caption?: ReactNode;
  ratio?: "16 / 9" | "9 / 16" | "1 / 1";
}
export function VideoStage({ children, caption, ratio = "16 / 9" }: VideoStageProps) {
  return (
    <div className="cb-video" style={{ aspectRatio: ratio }}>
      {children}
      {caption && (
        <div className="cb-video__caption">
          <span>{caption}</span>
        </div>
      )}
    </div>
  );
}

export interface TextChangeProps {
  before?: string;
  after?: string;
}
/** A change, proposed or made: what leaves is struck through, what enters is marked. */
export function TextChange({ before, after }: TextChangeProps) {
  return (
    <>
      {before && <del className="cb-del">{before}</del>}
      {before && after && " "}
      {after && <ins className="cb-ins">{after}</ins>}
    </>
  );
}

export interface LevelMeterProps {
  label: string;
  /** In dB, from −60 to 0. */ value: number;
}
export function LevelMeter({ label, value }: LevelMeterProps) {
  const text = useUiText();
  const t = `${String(Math.round(value)).replace("-", "−")} dB`;
  const hot = value > -3;
  return (
    <div className={cx("cb-meter", hot && "is-hot")}>
      <span>{label}</span>
      <div
        role="meter"
        aria-label={label}
        aria-valuemin={-60}
        aria-valuemax={0}
        aria-valuenow={value}
        aria-valuetext={hot ? `${t}, ${text.tooLoud}` : t}
      >
        <i style={{ width: `${Math.max(0, 100 + (value / 60) * 100)}%` }} />
      </div>
      <span>{hot ? text.tooLoud : t}</span>
    </div>
  );
}

export interface PictureProps {
  /** A frame of the video. Without it, the icon says what the file is. */ src?: string | null;
  icon?: IconName;
}
/** The small picture of a media or of a project. It says nothing by itself: the name is always beside it. */
export function Picture({ src, icon = "wave" }: PictureProps) {
  return (
    <span className="cb-picture" aria-hidden="true">
      {src ? <img src={src} alt="" /> : <Icon name={icon} size={22} />}
    </span>
  );
}

export interface ActionCardProps {
  icon: IconName;
  title: string;
  hint: string;
  href?: string;
  onClick?: () => void;
}
/** One of the few ways to begin, on the start screen. */
export function ActionCard({ icon, title, hint, href, onClick }: ActionCardProps) {
  const inside = (
    <>
      <Icon name={icon} size={24} />
      <span>
        <strong>{title}</strong>
        <small>{hint}</small>
      </span>
    </>
  );
  return href ? (
    <a className="cb-action" href={href}>
      {inside}
    </a>
  ) : (
    <button type="button" className="cb-action" onClick={onClick}>
      {inside}
    </button>
  );
}
