import {
  useId,
  type InputHTMLAttributes,
  type ReactNode,
  type SelectHTMLAttributes,
  type TextareaHTMLAttributes,
} from "react";
import { cx, Icon } from "./core";

interface FieldBase {
  label: string;
  /** Only when the context already says it, like a filter in a bar. Screen readers still hear it. */ hideLabel?: boolean;
  hint?: ReactNode;
  error?: string;
}
function Field({ id, label, hideLabel, hint, error, children }: FieldBase & { id: string; children: ReactNode }) {
  return (
    <div className="cb-field">
      <label htmlFor={id} className={cx(hideLabel && "cb-hidden")}>
        {label}
      </label>
      {children}
      {error ? (
        <p className="cb-field__error" id={`${id}-h`}>
          <Icon name="warn" size={15} />
          {error}
        </p>
      ) : (
        hint && (
          <p className="cb-field__hint" id={`${id}-h`}>
            {hint}
          </p>
        )
      )}
    </div>
  );
}
const describe = (id: string, p: FieldBase) => ({
  id,
  "aria-invalid": p.error ? true : undefined,
  "aria-describedby": p.error || p.hint ? `${id}-h` : undefined,
});

export interface TextFieldProps extends FieldBase, InputHTMLAttributes<HTMLInputElement> {}
export function TextField({ label, hideLabel, hint, error, ...rest }: TextFieldProps) {
  const id = useId();
  const f = { label, hideLabel, hint, error };
  return (
    <Field id={id} {...f}>
      <input type="text" className="cb-input" {...describe(id, f)} {...rest} />
    </Field>
  );
}

export interface TextAreaProps extends FieldBase, TextareaHTMLAttributes<HTMLTextAreaElement> {}
export function TextArea({ label, hideLabel, hint, error, ...rest }: TextAreaProps) {
  const id = useId();
  const f = { label, hideLabel, hint, error };
  return (
    <Field id={id} {...f}>
      <textarea rows={3} className="cb-input cb-input--area" {...describe(id, f)} {...rest} />
    </Field>
  );
}

export interface Option {
  value: string;
  label: string;
  disabled?: boolean;
}
export interface SelectProps extends FieldBase, SelectHTMLAttributes<HTMLSelectElement> {
  options: (Option | string)[];
}
const opt = (o: Option | string): Option => (typeof o === "string" ? { value: o, label: o } : o);
export function Select({ label, hideLabel, hint, error, options, ...rest }: SelectProps) {
  const id = useId();
  const f = { label, hideLabel, hint, error };
  return (
    <Field id={id} {...f}>
      <span className="cb-select">
        <select className="cb-input" {...describe(id, f)} {...rest}>
          {options.map(opt).map((o) => (
            <option key={o.value} value={o.value} disabled={o.disabled}>
              {o.label}
            </option>
          ))}
        </select>
        <Icon name="chevron-right" size={14} />
      </span>
    </Field>
  );
}

export interface SliderProps {
  label: string;
  value: number;
  onChange: (v: number) => void;
  min?: number;
  max?: number;
  step?: number;
  /** The value with its unit: "1.5 s", "−16 LUFS". */ format?: (v: number) => string;
  disabled?: boolean;
}
export function Slider({
  label,
  value,
  onChange,
  min = 0,
  max = 100,
  step = 1,
  format = String,
  disabled,
}: SliderProps) {
  const id = useId();
  return (
    <div className="cb-slider">
      <label htmlFor={id}>{label}</label>
      <output htmlFor={id}>{format(value)}</output>
      <input
        id={id}
        type="range"
        {...{ min, max, step, value, disabled }}
        aria-valuetext={format(value)}
        onChange={(e) => onChange(Number(e.target.value))}
      />
    </div>
  );
}

export interface EqualizerProps {
  label: string;
  bands: { id: string; /** "60", "1k". */ label: string; /** In full, for who listens: "60 Hz". */ name: string }[];
  /** In decibels, one for each band. */ values: number[];
  onChange: (values: number[]) => void;
  /** How far each band goes, up and down. */ range?: number;
  format?: (v: number) => string;
  disabled?: boolean;
}
/** One upright slider for each band. The arrow keys move the one that has the focus. */
export function Equalizer({ label, bands, values, onChange, range = 12, format = String, disabled }: EqualizerProps) {
  return (
    <div className="cb-equalizer" role="group" aria-label={label}>
      {bands.map((band, at) => (
        <label key={band.id} title={format(values[at] ?? 0)}>
          <input
            type="range"
            aria-label={band.name}
            aria-orientation="vertical"
            aria-valuetext={format(values[at] ?? 0)}
            min={-range}
            max={range}
            step={0.5}
            value={values[at] ?? 0}
            disabled={disabled}
            onChange={(e) => onChange(bands.map((_, i) => (i === at ? Number(e.target.value) : (values[i] ?? 0))))}
          />
          <span aria-hidden="true">{band.label}</span>
        </label>
      ))}
    </div>
  );
}

export interface ToggleProps {
  label: string;
  checked: boolean;
  onChange: (v: boolean) => void;
  hint?: ReactNode;
  hideLabel?: boolean;
  disabled?: boolean;
}
export function Toggle({ label, checked, onChange, hint, hideLabel, disabled }: ToggleProps) {
  return (
    <label className="cb-check">
      <input
        type="checkbox"
        role="switch"
        className="cb-switch"
        aria-label={hideLabel ? label : undefined}
        {...{ checked, disabled }}
        onChange={(e) => onChange(e.target.checked)}
      />
      {!hideLabel && (
        <span>
          <strong>{label}</strong>
          {hint && <small>{hint}</small>}
        </span>
      )}
    </label>
  );
}
export function Checkbox({ label, checked, onChange, hint, hideLabel, disabled }: ToggleProps) {
  return (
    <label className="cb-check">
      <input
        type="checkbox"
        className="cb-box"
        aria-label={hideLabel ? label : undefined}
        {...{ checked, disabled }}
        onChange={(e) => onChange(e.target.checked)}
      />
      {!hideLabel && (
        <span>
          {label}
          {hint && <small>{hint}</small>}
        </span>
      )}
    </label>
  );
}

export interface Choice extends Option {
  hint?: ReactNode;
}
export interface RadioCardsProps {
  label: string;
  options: Choice[];
  value: string;
  onChange: (v: string) => void;
  columns?: 1 | 2 | 3;
  hideLabel?: boolean;
}
export function RadioCards({ label, options, value, onChange, columns = 1, hideLabel }: RadioCardsProps) {
  const name = useId();
  return (
    <fieldset className="cb-cards">
      <legend className={cx(hideLabel && "cb-hidden")}>{label}</legend>
      <div style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }}>
        {options.map((o) => (
          <label key={o.value} className={cx("cb-card", o.value === value && "is-on", o.disabled && "is-off")}>
            <input
              type="radio"
              name={name}
              checked={o.value === value}
              disabled={o.disabled}
              onChange={() => onChange(o.value)}
            />
            <span>
              <strong>{o.label}</strong>
              {o.hint && <small>{o.hint}</small>}
            </span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}

export interface SegmentedProps {
  label: string;
  options: (Option | string)[];
  value: string;
  onChange: (v: string) => void;
  showLabel?: boolean;
}
export function Segmented({ label, options, value, onChange, showLabel }: SegmentedProps) {
  const name = useId();
  return (
    <fieldset className="cb-segmented">
      <legend className={cx(!showLabel && "cb-hidden")}>{label}</legend>
      <div>
        {options.map(opt).map((o) => (
          <label key={o.value}>
            <input
              type="radio"
              name={name}
              checked={o.value === value}
              disabled={o.disabled}
              onChange={() => onChange(o.value)}
            />
            <span>{o.label}</span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}

export interface SwatchesProps {
  label: string;
  colors: { value: string; name: string }[];
  value: string;
  onChange: (v: string) => void;
}
export function Swatches({ label, colors, value, onChange }: SwatchesProps) {
  const name = useId();
  return (
    <fieldset className="cb-swatches">
      <legend>{label}</legend>
      <div>
        {colors.map((c) => (
          <label key={c.value} title={c.name}>
            <input
              type="radio"
              name={name}
              aria-label={c.name}
              checked={c.value === value}
              onChange={() => onChange(c.value)}
            />
            <span style={{ background: c.value }} />
          </label>
        ))}
      </div>
    </fieldset>
  );
}
