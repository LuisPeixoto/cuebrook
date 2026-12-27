import type { ReactNode } from "react";
import { Chip, type ChipProps, cx, IconButton } from "./core";
import { formatTime, TextChange } from "./media";

export interface SuggestionRowProps {
  start: number;
  /** What kind of change it is. */ kind: string;
  /** The passage, cut where it would change. */ parts: { text: string; after?: string | null }[];
  /** Why, in one sentence. */ reason?: ReactNode;
  language?: string;
  selected?: boolean;
  onSelect?: () => void;
  actions?: ReactNode;
}
/** One change that a review proposes, with what leaves and what enters. */
export function SuggestionRow(props: SuggestionRowProps) {
  const { start, kind, parts, reason, language, selected, onSelect, actions } = props;
  return (
    // The keyboard gets here by the buttons inside. A click anywhere is only a shortcut for the mouse.
    <div className={cx("cb-suggestion", selected && "is-selected")} onClick={onSelect}>
      <div className="cb-suggestion__head">
        <span className="cb-row">
          <time>{formatTime(start)}</time>
          <Chip tone="violet">{kind}</Chip>
        </span>
        {actions && <span className="cb-row">{actions}</span>}
      </div>
      <p lang={language} dir="auto">
        {parts.map((part, at) =>
          part.after == null ? (
            <span key={at}>{part.text}</span>
          ) : (
            <TextChange key={at} before={part.text || undefined} after={part.after || undefined} />
          ),
        )}
      </p>
      {reason && <small>{reason}</small>}
    </div>
  );
}

export type MarkTone = 1 | 2 | 3 | 4 | 5 | 6;
export interface MarkedRowProps {
  /** What the passage is. */ label?: string;
  tone?: ChipProps["tone"];
  parts: { text: string; tone?: MarkTone; title?: string }[];
  language?: string;
  time?: ReactNode;
}
/** A passage with its names underlined, and what kind of speech it is. */
export function MarkedRow({ label, tone = "neutral", parts, language, time }: MarkedRowProps) {
  return (
    <div className="cb-marked">
      <span className="cb-marked__label">
        {label && <Chip tone={tone}>{label}</Chip>}
        {time}
      </span>
      <p lang={language} dir="auto">
        {parts.map((part, at) =>
          part.tone ? (
            <b key={at} data-tone={part.tone} title={part.title}>
              {part.text}
            </b>
          ) : (
            <span key={at}>{part.text}</span>
          ),
        )}
      </p>
    </div>
  );
}

export interface QuoteRowProps {
  text: string;
  language?: string;
  who?: string;
  time?: ReactNode;
  copyLabel: string;
  onCopy: () => void;
}
/** Words of someone, exactly as they were said, with the moment. */
export function QuoteRow({ text, language, who, time, copyLabel, onCopy }: QuoteRowProps) {
  return (
    <figure className="cb-quote">
      <blockquote lang={language} dir="auto">
        “{text}”
      </blockquote>
      <figcaption>
        {who && <span>{who}</span>}
        {time}
        <IconButton icon="copy" label={copyLabel} onClick={onCopy} />
      </figcaption>
    </figure>
  );
}
