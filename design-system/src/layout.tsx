import { useId, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { cx, Icon, Logo, PrivacyBadge } from "./core";
import type { IconName } from "./icons";
import { fill, useUiText } from "./text";

export interface NavItem {
  id: string;
  label: string;
  icon: IconName;
  href?: string;
  badge?: number;
}
export interface AppShellProps {
  nav: NavItem[];
  active: string;
  onNavigate?: (id: string) => void;
  /** Inside a project the menu shows only icons, to give room to the work. */ compact?: boolean;
  /** Where the person is: "Folder / Project". */ location?: string;
  /** External service in use now. */ external?: string;
  /** A connection that sends nothing, such as a download. */ connected?: string;
  /** Search, tasks and notifications. */ tools?: ReactNode;
  /** Steps of the project, under the top bar. */ tabs?: ReactNode;
  /** The timeline, fixed to the foot of the work area. */ footer?: ReactNode;
  status?: ReactNode[];
  children: ReactNode;
}
export function AppShell({
  nav,
  active,
  onNavigate,
  compact,
  location,
  external,
  connected,
  tools,
  tabs,
  footer,
  status,
  children,
}: AppShellProps) {
  const text = useUiText();
  return (
    <div className="cb cb-frame">
      <div className={cx("cb-shell", compact && "cb-shell--compact")}>
        <header className="cb-shell__top">
          <Logo />
          {location && (
            <span className="cb-shell__where" title={location}>
              {location}
            </span>
          )}
          <span className="cb-shell__gap" />
          <PrivacyBadge external={external} connected={connected} />
          {tools}
        </header>
        <nav className="cb-shell__nav" aria-label={text.mainMenu}>
          {nav.map((n) => (
            <a
              key={n.id}
              href={n.href ?? `#${n.id}`}
              aria-current={n.id === active ? "page" : undefined}
              title={n.label}
              onClick={
                onNavigate &&
                ((e) => {
                  e.preventDefault();
                  onNavigate(n.id);
                })
              }
            >
              <Icon name={n.icon} />
              <span className="cb-shell__label">{n.label}</span>
              {!!n.badge && <span className="cb-shell__badge">{n.badge}</span>}
            </a>
          ))}
        </nav>
        <div className="cb-shell__body">
          {tabs}
          <main>{children}</main>
          {footer}
        </div>
        {status && (
          <footer className="cb-shell__status">
            {status.map((s, i) => (
              <span key={i}>{s}</span>
            ))}
          </footer>
        )}
      </div>
    </div>
  );
}

export interface StepTabsProps {
  label: string;
  tabs: { id: string; label: string; href?: string }[];
  active: string;
  onChange?: (id: string) => void;
  /** The choice of the open file. */ children?: ReactNode;
}
export function StepTabs({ label, tabs, active, onChange, children }: StepTabsProps) {
  return (
    <nav className="cb-tabs" aria-label={label}>
      <div className="cb-tabs__list">
        {tabs.map((t) => (
          <a
            key={t.id}
            href={t.href ?? `#${t.id}`}
            aria-current={t.id === active ? "page" : undefined}
            onClick={
              onChange &&
              ((e) => {
                e.preventDefault();
                onChange(t.id);
              })
            }
          >
            {t.label}
          </a>
        ))}
      </div>
      {children && <div className="cb-tabs__side">{children}</div>}
    </nav>
  );
}

export interface PageHeaderProps {
  title: string;
  description?: ReactNode;
  actions?: ReactNode;
}
export function PageHeader({ title, description, actions }: PageHeaderProps) {
  return (
    <div className="cb-page-header">
      <div>
        <h1 className="text-title">{title}</h1>
        {description && <p>{description}</p>}
      </div>
      {actions && <div className="cb-row">{actions}</div>}
    </div>
  );
}

export interface PanelProps {
  title?: string;
  actions?: ReactNode;
  /** Red outline: asks for a decision. */ urgent?: boolean;
  children: ReactNode;
}
export function Panel({ title, actions, urgent, children }: PanelProps) {
  const id = useId();
  return (
    <div
      role={title ? "group" : undefined}
      className={cx("cb-panel", urgent && "cb-panel--urgent")}
      aria-labelledby={title ? id : undefined}
    >
      {title && (
        <header>
          <h2 className="text-panel" id={id}>
            {title}
          </h2>
          {actions && <div className="cb-row">{actions}</div>}
        </header>
      )}
      {children}
    </div>
  );
}

export interface KeyValuesProps {
  items: { label: string; value: ReactNode }[];
}
export function KeyValues({ items }: KeyValuesProps) {
  return (
    <dl className="cb-kv">
      {items.map((i) => (
        <div key={i.label}>
          <dt>{i.label}</dt>
          <dd>{i.value}</dd>
        </div>
      ))}
    </dl>
  );
}

export interface Column<T> {
  id: string;
  label: string;
  /** Width in %. */ width?: number;
  align?: "start" | "end";
  render: (row: T) => ReactNode;
  /** Lets the user sort by this column. */ sort?: (a: T, b: T) => number;
}
export interface DataTableProps<T> {
  caption: string;
  columns: Column<T>[];
  rows: T[];
  rowKey: (row: T) => string;
  selected?: string;
  onSelect?: (key: string) => void;
  dense?: boolean;
  empty?: ReactNode;
  /** The width, in px, where every column still fits. In less than that the table scrolls. */ minWidth?: number;
}
export function DataTable<T>({
  caption,
  columns,
  rows,
  rowKey,
  selected,
  onSelect,
  dense,
  empty,
  minWidth,
}: DataTableProps<T>) {
  const text = useUiText();
  const [s, setS] = useState<{ id: string; down: boolean } | null>(null);
  const by = s && columns.find((c) => c.id === s.id)?.sort;
  const list = by ? [...rows].sort((a, b) => (s.down ? -by(a, b) : by(a, b))) : rows;
  return (
    <div className={cx("cb-table", dense && "cb-table--dense")} tabIndex={0} role="region" aria-label={caption}>
      <table style={{ minWidth }}>
        <caption className="cb-hidden">{caption}</caption>
        <thead>
          <tr>
            {columns.map((c) => (
              <th
                key={c.id}
                scope="col"
                data-align={c.align}
                style={{ width: c.width && `${c.width}%` }}
                aria-sort={c.sort && s?.id === c.id ? (s.down ? "descending" : "ascending") : undefined}
              >
                {c.sort ? (
                  <button type="button" onClick={() => setS({ id: c.id, down: s?.id === c.id && !s.down })}>
                    {c.label}
                    <Icon name={s?.id === c.id && s.down ? "arrow-down" : "arrow-up"} size={12} />
                  </button>
                ) : (
                  c.label || <span className="cb-hidden">{text.actions}</span>
                )}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {list.map((r) => {
            const k = rowKey(r);
            return (
              <tr
                key={k}
                data-selected={k === selected || undefined}
                data-clickable={!!onSelect || undefined}
                onClick={onSelect && (() => onSelect(k))}
              >
                {columns.map((c, i) => {
                  const Cell = i ? "td" : "th";
                  return (
                    <Cell key={c.id} scope={i ? undefined : "row"} data-align={c.align}>
                      {!i && onSelect ? (
                        <button type="button" aria-pressed={k === selected}>
                          {c.render(r)}
                        </button>
                      ) : (
                        c.render(r)
                      )}
                    </Cell>
                  );
                })}
              </tr>
            );
          })}
        </tbody>
      </table>
      {!rows.length && <p className="cb-table__empty">{empty ?? text.nothingYet}</p>}
    </div>
  );
}

export interface SplitPaneProps {
  /** Name of the side panel, read aloud while resizing. */ sideLabel: string;
  side: ReactNode;
  children: ReactNode;
  defaultSize?: number;
  min?: number;
  max?: number;
  onResize?: (px: number) => void;
}
export function SplitPane({
  sideLabel,
  side,
  children,
  defaultSize = 340,
  min = 260,
  max = 560,
  onResize,
}: SplitPaneProps) {
  const text = useUiText();
  const [w, setW] = useState(defaultSize);
  const set = (v: number) => {
    const n = Math.min(max, Math.max(min, v));
    setW(n);
    onResize?.(n);
  };
  const key = (e: KeyboardEvent) => {
    const d = { ArrowLeft: 16, ArrowRight: -16 }[e.key];
    if (d) {
      e.preventDefault();
      set(w + d);
    }
  };
  const move = (e: PointerEvent<HTMLDivElement>) => {
    if (e.currentTarget.hasPointerCapture(e.pointerId))
      set(e.currentTarget.parentElement!.getBoundingClientRect().right - e.clientX);
  };
  return (
    <div className="cb-split-room">
      <div className="cb-split" style={{ gridTemplateColumns: `minmax(0, 1fr) 12px ${w}px` }}>
        <div>{children}</div>
        <div
          className="cb-split__bar"
          role="separator"
          aria-orientation="vertical"
          aria-label={fill(text.widthOf, { name: sideLabel })}
          aria-valuenow={w}
          aria-valuemin={min}
          aria-valuemax={max}
          tabIndex={0}
          onKeyDown={key}
          onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
          onPointerMove={move}
          onDoubleClick={() => set(defaultSize)}
        />
        <aside aria-label={sideLabel}>{side}</aside>
      </div>
    </div>
  );
}
