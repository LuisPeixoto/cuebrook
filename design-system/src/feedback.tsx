import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { cx, Icon, IconButton, Logo } from "./core";
import type { IconName } from "./icons";
import { fill, useUiText } from "./text";

export interface DialogProps {
  open: boolean;
  onClose: () => void;
  title: string;
  children: ReactNode;
  /** From left to right: give up, alternatives, go on. */ actions: ReactNode;
}
export function Dialog({ open, onClose, title, children, actions }: DialogProps) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open]);
  return (
    <dialog ref={ref} className="cb cb-dialog" aria-labelledby={id} onClose={onClose}>
      <h2 className="text-dialog" id={id}>
        {title}
      </h2>
      <div className="cb-dialog__body">{children}</div>
      <footer className="cb-row">{actions}</footer>
    </dialog>
  );
}

const toneIcon = { positive: "check", warning: "warn", negative: "warn", info: "help" } as const;
export interface NoticeProps {
  tone: keyof typeof toneIcon;
  title: string;
  children?: ReactNode;
  actions?: ReactNode;
}
export function Notice({ tone, title, children, actions }: NoticeProps) {
  return (
    <div className={cx("cb-notice", `cb-notice--${tone}`)} role={tone === "negative" ? "alert" : "status"}>
      <Icon name={toneIcon[tone]} size={22} />
      <div>
        <strong>{title}</strong>
        {children && <p>{children}</p>}
      </div>
      {actions && <div className="cb-row">{actions}</div>}
    </div>
  );
}

export interface ToastProps {
  title: string;
  children?: ReactNode;
  actions?: ReactNode;
  onClose: () => void;
}
export function Toast({ title, children, actions, onClose }: ToastProps) {
  const text = useUiText();
  return (
    <div className="cb-toast" role="status">
      <header>
        <Logo size={22} />
        <IconButton icon="close" label={text.closeNotice} onClick={onClose} />
      </header>
      <strong>{title}</strong>
      {children && <p>{children}</p>}
      {actions && <div className="cb-row">{actions}</div>}
    </div>
  );
}

export interface EmptyStateProps {
  title: string;
  children?: ReactNode;
  actions?: ReactNode;
}
export function EmptyState({ title, children, actions }: EmptyStateProps) {
  return (
    <div className="cb-empty">
      <Logo size={96} wordmark={false} />
      <h2>{title}</h2>
      {children && <p>{children}</p>}
      {actions && <div className="cb-row">{actions}</div>}
    </div>
  );
}

export interface LoadingProps {
  /** What is being read: "Lendo o projeto". */
  label: string;
  /** How many lines the content will have, so the screen does not jump when it arrives. */
  lines?: number;
}
export function Loading({ label, lines = 3 }: LoadingProps) {
  return (
    <div className="cb-loading" role="status">
      <span>{label}</span>
      {Array.from({ length: lines }, (_, i) => (
        <i key={i} aria-hidden="true" />
      ))}
    </div>
  );
}

export interface DropZoneProps {
  title: string;
  hint?: ReactNode;
  accept?: string;
  /** In a browser: the files themselves. */ onFiles?: (files: File[]) => void;
  multiple?: boolean;
  /** In the desktop app: opens the window of the system. Dropped files arrive by the core, that says when they are `over`. */
  onPick?: () => void;
  over?: boolean;
}
export function DropZone({ title, hint, accept, onFiles, multiple = true, onPick, over: outside }: DropZoneProps) {
  const text = useUiText();
  const [inside, setOver] = useState(false);
  const over = outside ?? inside;
  if (onPick)
    return (
      <button type="button" className={cx("cb-drop", over && "is-over")} onClick={onPick}>
        <Icon name="down" size={28} />
        <strong>{over ? text.dropToAdd : title}</strong>
        {hint && <span>{hint}</span>}
      </button>
    );
  return (
    <label
      className={cx("cb-drop", over && "is-over")}
      onDragOver={(e) => {
        e.preventDefault();
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        e.preventDefault();
        setOver(false);
        onFiles?.([...e.dataTransfer.files]);
      }}
    >
      <input
        type="file"
        className="cb-hidden"
        {...{ accept, multiple }}
        onChange={(e) => {
          onFiles?.([...(e.target.files ?? [])]);
          e.target.value = "";
        }}
      />
      <Icon name="down" size={28} />
      <strong>{over ? text.dropToAdd : title}</strong>
      {hint && <span>{hint}</span>}
    </label>
  );
}

export interface MenuItem {
  id: string;
  label: string;
  icon?: IconName;
  keys?: string;
  /** An action that deletes: red, apart, at the end. */ danger?: boolean;
  disabled?: boolean;
}
export interface MenuProps {
  label: string;
  items: MenuItem[];
  onPick: (id: string) => void;
  onClose?: () => void;
}
export function Menu({ label, items, onPick, onClose }: MenuProps) {
  const ref = useRef<HTMLDivElement>(null);
  const key = (e: KeyboardEvent) => {
    if (e.key === "Escape") return onClose?.();
    const b = [...(ref.current?.querySelectorAll<HTMLButtonElement>("button:enabled") ?? [])];
    const i = b.indexOf(document.activeElement as HTMLButtonElement);
    const n = { ArrowDown: i + 1, ArrowUp: i - 1 + b.length, Home: 0, End: b.length - 1 }[e.key];
    if (n !== undefined) {
      e.preventDefault();
      b[n % b.length]?.focus();
    }
  };
  return (
    <div ref={ref} className="cb-menu" role="menu" aria-label={label} onKeyDown={key}>
      {items.map((m) => (
        <button
          key={m.id}
          type="button"
          role="menuitem"
          disabled={m.disabled}
          data-danger={m.danger || undefined}
          onClick={() => onPick(m.id)}
        >
          {m.icon && <Icon name={m.icon} size={16} />}
          <span>{m.label}</span>
          {m.keys && <kbd>{m.keys}</kbd>}
        </button>
      ))}
    </div>
  );
}

export interface MenuButtonProps {
  /** What the actions are about: the name of the project or of the file. */
  name: string;
  items: MenuItem[];
  onPick: (id: string) => void;
}
interface FloatProps extends MenuProps {
  /** The button it belongs to, or the point where a person clicked. */ at: HTMLElement | { x: number; y: number };
  onClose: () => void;
}
/** A menu over everything, so a table never cuts it. It stays inside the window. */
function FloatingMenu({ at, label, items, onPick, onClose }: FloatProps) {
  const float = useRef<HTMLDivElement>(null);
  const latest = useRef(onClose);
  useEffect(() => {
    latest.current = onClose;
  });
  useEffect(() => {
    const f = float.current;
    if (!f) return;
    f.showPopover();
    const size = f.getBoundingClientRect();
    const isButton = at instanceof HTMLElement;
    const box = isButton
      ? at.getBoundingClientRect()
      : { left: at.x, right: at.x + size.width, top: at.y, bottom: at.y };
    const gap = isButton ? 4 : 0;
    const below = box.bottom + gap + size.height + 8 <= innerHeight;
    f.style.top = `${Math.max(8, below ? box.bottom + gap : box.top - gap - size.height)}px`;
    f.style.left = `${Math.max(8, Math.min(box.right - size.width, innerWidth - size.width - 8))}px`;
    f.querySelector<HTMLButtonElement>("button:enabled")?.focus();
    const away = (e: Event) => {
      if (!f.contains(e.target as Node) && !(at instanceof HTMLElement && at.contains(e.target as Node)))
        latest.current();
    };
    addEventListener("pointerdown", away);
    addEventListener("scroll", away, true);
    addEventListener("resize", away);
    return () => {
      removeEventListener("pointerdown", away);
      removeEventListener("scroll", away, true);
      removeEventListener("resize", away);
    };
  }, [at]);
  return (
    <div
      ref={float}
      popover="manual"
      className="cb-float"
      onClick={(e) => e.stopPropagation()}
      onKeyDown={(e) => e.key === "Tab" && onClose()}
    >
      <Menu label={label} items={items} onClose={onClose} onPick={onPick} />
    </div>
  );
}

export interface ContextMenuProps {
  /** Where the person clicked. Empty, there is no menu. */ at: { x: number; y: number } | null;
  label: string;
  items: MenuItem[];
  onPick: (id: string) => void;
  onClose: () => void;
}
/** The menu of the right button, or of the menu key, over something that has no three dots of its own. */
export function ContextMenu({ at, onPick, onClose, ...rest }: ContextMenuProps) {
  const back = useRef<HTMLElement | null>(null);
  useEffect(() => {
    if (at) back.current = document.activeElement as HTMLElement | null;
  }, [at]);
  if (!at) return null;
  const close = () => {
    onClose();
    back.current?.focus?.();
  };
  return (
    <FloatingMenu
      {...rest}
      at={at}
      onClose={close}
      onPick={(id) => {
        close();
        onPick(id);
      }}
    />
  );
}

/** Three dots that open a menu. The right button over the row that has them opens the same menu. */
export function MenuButton({ name, items, onPick }: MenuButtonProps) {
  const text = useUiText();
  const button = useRef<HTMLButtonElement>(null);
  const [at, setAt] = useState<FloatProps["at"] | null>(null);
  const label = fill(text.moreActions, { name });
  useEffect(() => {
    const row = button.current?.closest<HTMLElement>("tr, li, .cb-item");
    if (!row) return;
    const open = (e: globalThis.MouseEvent) => {
      if ((e.target as HTMLElement).closest("input, textarea")) return;
      e.preventDefault();
      // The key of the menu has no point of its own.
      setAt(e.clientX || e.clientY ? { x: e.clientX, y: e.clientY } : button.current);
    };
    row.addEventListener("contextmenu", open);
    return () => row.removeEventListener("contextmenu", open);
  }, []);
  const close = (back: boolean) => {
    setAt(null);
    if (back) button.current?.focus();
  };
  return (
    <>
      <button
        ref={button}
        type="button"
        className="cb-more"
        aria-label={label}
        title={text.actions}
        aria-haspopup="menu"
        aria-expanded={!!at}
        onClick={(e) => {
          e.stopPropagation();
          setAt(at ? null : button.current);
        }}
      >
        <Icon name="more" />
      </button>
      {at && (
        <FloatingMenu
          at={at}
          label={label}
          items={items}
          onClose={() => close(true)}
          onPick={(id) => {
            close(true);
            onPick(id);
          }}
        />
      )}
    </>
  );
}

export interface SearchButtonProps {
  label: string;
  /** The keys that open it too. */ keys?: string;
  onClick: () => void;
}
/** Looks like a field and opens the search over the whole app. */
export function SearchButton({ label, keys, onClick }: SearchButtonProps) {
  return (
    <button type="button" className="cb-search" title={label} aria-haspopup="dialog" onClick={onClick}>
      <Icon name="search" size={16} />
      <span>{label}</span>
      {keys && <kbd>{keys}</kbd>}
    </button>
  );
}

export interface PaletteItem {
  id: string;
  icon: IconName;
  title: ReactNode;
  detail?: string;
  keys?: string;
}
export interface PaletteProps {
  open: boolean;
  onClose: () => void;
  /** What the field is for. */ label: string;
  value: string;
  onChange: (value: string) => void;
  groups: { id: string; label: string; items: PaletteItem[] }[];
  onPick: (id: string) => void;
  /** Right of the chosen line: what Enter does. */ enter: string;
  /** Said when nothing was found. */ empty: string;
  close: string;
  footer?: ReactNode;
}
/** A field that searches everything and runs commands. The arrows choose and Enter opens, with the cursor always in the field. */
export function Palette(props: PaletteProps) {
  const { open, onClose, label, value, onChange, groups, onPick, enter, empty, close, footer } = props;
  const ref = useRef<HTMLDialogElement>(null);
  const list = useId();
  const items = groups.flatMap((group) => group.items);
  const [chosen, setChosen] = useState<string | null>(null);
  const at = Math.max(
    0,
    items.findIndex((item) => item.id === chosen),
  );
  useEffect(() => {
    if (open) ref.current?.showModal();
    else ref.current?.close();
  }, [open]);
  useEffect(() => {
    ref.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [at]);
  const key = (e: KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    const to = { ArrowDown: at + 1, ArrowUp: at - 1 }[e.key];
    if (to !== undefined && items.length) {
      e.preventDefault();
      setChosen(items[(to + items.length) % items.length].id);
    }
    if (e.key === "Enter" && items[at]) {
      e.preventDefault();
      onPick(items[at].id);
    }
  };
  if (!open) return null;
  return (
    <dialog
      ref={ref}
      className="cb cb-palette"
      aria-label={label}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClick={(e) => e.target === ref.current && onClose()}
    >
      <div className="cb-palette__field">
        <Icon name="search" size={20} />
        <input
          type="text"
          role="combobox"
          aria-label={label}
          aria-expanded="true"
          aria-controls={list}
          aria-activedescendant={items[at] && `${list}-${items[at].id}`}
          placeholder={label}
          autoFocus
          spellCheck={false}
          value={value}
          onChange={(e) => {
            setChosen(null);
            onChange(e.target.value);
          }}
          onKeyDown={key}
        />
        <button type="button" onClick={onClose}>
          {close}
        </button>
      </div>
      <div id={list} role="listbox" aria-label={label} className="cb-palette__list">
        {groups
          .filter((group) => group.items.length)
          .map((group) => (
            <div key={group.id} role="group" aria-label={group.label}>
              <strong>{group.label}</strong>
              {group.items.map((item) => (
                <div
                  key={item.id}
                  id={`${list}-${item.id}`}
                  role="option"
                  aria-selected={item === items[at]}
                  onPointerMove={() => item !== items[at] && setChosen(item.id)}
                  onClick={() => onPick(item.id)}
                >
                  <Icon name={item.icon} />
                  <span>
                    <b>{item.title}</b>
                    {item.detail && <small>{item.detail}</small>}
                  </span>
                  {(item.keys || item === items[at]) && <small>{item.keys ?? enter}</small>}
                </div>
              ))}
            </div>
          ))}
      </div>
      {!items.length && <p role="status">{empty}</p>}
      {footer && <div className="cb-palette__foot">{footer}</div>}
    </dialog>
  );
}
