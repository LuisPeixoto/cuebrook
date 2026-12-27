import { Fragment, type ButtonHTMLAttributes, type ReactNode } from "react";
import { icons, type IconName } from "./icons";
import { fill, useUiText } from "./text";

export type Tone = "neutral" | "accent" | "positive" | "warning" | "negative" | "info" | "violet";
/** Number of the speaker in the project, from 1. The colours start again after the sixth. */
export type SpeakerTone = number;
export const cx = (...c: (string | false | null | undefined)[]) => c.filter(Boolean).join(" ");
export const speakerVar = (n: SpeakerTone) => `var(--speaker-${((n - 1) % 6) + 1})`;

export interface IconProps {
  name: IconName;
  size?: number;
  /** Only when the icon stands without text and outside a button. */ label?: string;
}
export function Icon({ name, size = 18, label }: IconProps) {
  return (
    <svg
      className="cb-icon"
      viewBox="0 0 24 24"
      width={size}
      height={size}
      {...(label ? { role: "img", "aria-label": label } : { "aria-hidden": true })}
    >
      <path d={icons[name]} />
    </svg>
  );
}

export interface LogoProps {
  size?: number;
  wordmark?: boolean;
  /** On `brand-signal`, use "signal". */ on?: "surface" | "signal";
}
export function Logo({ size = 28, wordmark = true, on = "surface" }: LogoProps) {
  const q = (x: number) => `M${x} 18h36v28c0 19-13 32-32 34v-15c9-2 14-7 15-15h-19z`;
  return (
    <span
      className={cx("cb-logo", on === "signal" && "cb-logo--signal")}
      role="img"
      aria-label="Cuebrook"
      style={{ fontSize: size * 0.72 }}
    >
      <svg viewBox="8 18 80 62" width={size} height={size * 0.775} aria-hidden="true">
        <path d={q(8)} />
        <path d={q(52)} />
      </svg>
      {wordmark && <span aria-hidden="true">Cuebrook</span>}
    </span>
  );
}

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  /** primary: the next step, one per screen. strong: the main action of a panel. */
  variant?: "primary" | "strong" | "secondary" | "quiet" | "danger";
  icon?: IconName;
  full?: boolean;
  /** The action started and has not ended. The button keeps its place and its words, and does not start again. */
  busy?: boolean;
  /** Becomes a link to another screen. */ href?: string;
}
export function Button({ variant = "secondary", icon, full, busy, href, className, children, ...rest }: ButtonProps) {
  const c = cx("cb-button", `cb-button--${variant}`, full && "cb-button--full", busy && "is-busy", className);
  const body = (
    <>
      {icon && <Icon name={icon} size={16} />}
      {children}
    </>
  );
  return href ? (
    <a className={c} href={href}>
      {body}
    </a>
  ) : (
    <button type="button" className={c} aria-busy={busy || undefined} {...rest} disabled={busy || rest.disabled}>
      {body}
    </button>
  );
}

export interface IconButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children"> {
  icon: IconName;
  /** What the button does. It is the tooltip too. */ label: string;
  /** Solid black: play, pause or a mode that is on. */ filled?: boolean;
  pressed?: boolean;
  count?: number;
}
export function IconButton({ icon, label, filled, pressed, count, className, ...rest }: IconButtonProps) {
  return (
    <button
      type="button"
      className={cx("cb-icon-button", (filled || pressed) && "cb-icon-button--filled", className)}
      aria-label={count ? `${label}, ${count}` : label}
      title={label}
      aria-pressed={pressed}
      {...rest}
    >
      <Icon name={icon} size={17} />
      {!!count && (
        <span className="cb-icon-button__count" aria-hidden="true">
          {count}
        </span>
      )}
    </button>
  );
}

export interface ChipProps {
  tone?: Tone;
  icon?: IconName;
  /** A chip the user can remove. */ onRemove?: () => void;
  children: string;
}
export function Chip({ tone = "neutral", icon, onRemove, children }: ChipProps) {
  const text = useUiText();
  return (
    <span className={cx("cb-chip", `cb-chip--${tone}`)}>
      {icon && <Icon name={icon} size={13} />}
      {children}
      {onRemove && (
        <button type="button" aria-label={fill(text.remove, { name: children })} onClick={onRemove}>
          <Icon name="close" size={13} />
        </button>
      )}
    </span>
  );
}

export interface KbdProps {
  keys: string[];
}
export function Kbd({ keys }: KbdProps) {
  return (
    <span className="cb-kbd">
      {keys.map((k, at) => (
        // The space is not seen, and keeps the names apart for who hears them.
        <Fragment key={k}>
          {at > 0 && " "}
          <kbd>{k}</kbd>
        </Fragment>
      ))}
    </span>
  );
}

export interface CodeBlockProps {
  /** What it is, for who does not see it. */ label: string;
  children: string;
}
/** What is typed in a terminal, or what a program answers. A long line breaks, and nothing is cut. */
export function CodeBlock({ label, children }: CodeBlockProps) {
  return (
    <pre className="cb-code" role="group" aria-label={label} translate="no">
      <code>{children}</code>
    </pre>
  );
}

export interface ShortcutFieldProps {
  /** The action that the keys do. */ label: string;
  keys: string[];
  /** It is waiting for the new keys. */ recording?: boolean;
  /** Said while it waits. */ prompt: string;
  warn?: boolean;
  onClick: () => void;
}
/** The keys of an action. A click makes it wait for other ones. */
export function ShortcutField({ label, keys, recording, prompt, warn, onClick }: ShortcutFieldProps) {
  return (
    <button
      type="button"
      className={cx("cb-shortcut", recording && "is-recording", warn && "is-warning")}
      aria-label={`${label}: ${recording ? prompt : keys.join(" ")}`}
      aria-pressed={!!recording}
      onClick={onClick}
    >
      {recording ? prompt : <Kbd keys={keys} />}
      {warn && <Icon name="warn" size={16} />}
    </button>
  );
}

export interface ProgressProps {
  /** From 0 to 100. Without it, shows work with no known end. */ value?: number;
  label: string;
  /** Right of the name: time left, size, step. */ detail?: ReactNode;
  /** Below the bar. */ hint?: ReactNode;
  tone?: "accent" | "info" | "warning";
  size?: "sm" | "md" | "lg";
  hideLabel?: boolean;
}
export function Progress({ value, label, detail, hint, tone = "accent", size = "md", hideLabel }: ProgressProps) {
  return (
    <div className={cx("cb-progress", `cb-progress--${tone}`, `cb-progress--${size}`)}>
      {!hideLabel && (
        <div className="cb-progress__head">
          <span>{label}</span>
          <span>{detail ?? (value !== undefined && `${Math.round(value)}%`)}</span>
        </div>
      )}
      <div
        className={cx("cb-progress__bar", value === undefined && "is-working")}
        role="progressbar"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={value}
      >
        <div style={{ width: value === undefined ? undefined : `${value}%` }} />
      </div>
      {hint && <div className="cb-progress__hint">{hint}</div>}
    </div>
  );
}

export interface PrivacyBadgeProps {
  /** Name of the service that receives data. Empty: nothing leaves the computer. */ external?: string;
  /** Why there is a connection that sends nothing: a model that is arriving. */ connected?: string;
}
export function PrivacyBadge({ external, connected }: PrivacyBadgeProps) {
  const text = useUiText();
  return (
    <span className={cx("cb-privacy", (external || connected) && "cb-privacy--external")} role="status">
      <Icon name={external || connected ? "cloud" : "lock"} size={15} />
      <span className="cb-privacy__text">
        {external ? fill(text.sendingTo, { name: external }) : (connected ?? text.allLocal)}
      </span>
    </span>
  );
}
