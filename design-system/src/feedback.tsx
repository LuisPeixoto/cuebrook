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
  children: ReactNode;
  actions: ReactNode;
}
export function EmptyState({ title, children, actions }: EmptyStateProps) {
  return (
    <div className="cb-empty">
      <Logo size={96} wordmark={false} />
      <h2>{title}</h2>
      <p>{children}</p>
      <div className="cb-row">{actions}</div>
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
/** Three dots that open a menu. The menu floats over everything, so a table never cuts it. */
export function MenuButton({ name, items, onPick }: MenuButtonProps) {
  const text = useUiText();
  const button = useRef<HTMLButtonElement>(null);
  const float = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const label = fill(text.moreActions, { name });
  const close = (back: boolean) => {
    setOpen(false);
    if (back) button.current?.focus();
  };
  useEffect(() => {
    const [b, f] = [button.current, float.current];
    if (!open || !b || !f) return;
    f.showPopover();
    const [at, size] = [b.getBoundingClientRect(), f.getBoundingClientRect()];
    const below = at.bottom + size.height + 8 <= innerHeight;
    f.style.top = `${Math.max(8, below ? at.bottom + 4 : at.top - size.height - 4)}px`;
    f.style.left = `${Math.max(8, Math.min(at.right - size.width, innerWidth - size.width - 8))}px`;
    f.querySelector<HTMLButtonElement>("button:enabled")?.focus();
    const away = (e: Event) => {
      if (!f.contains(e.target as Node) && !b.contains(e.target as Node)) setOpen(false);
    };
    addEventListener("pointerdown", away);
    addEventListener("scroll", away, true);
    addEventListener("resize", away);
    return () => {
      removeEventListener("pointerdown", away);
      removeEventListener("scroll", away, true);
      removeEventListener("resize", away);
    };
  }, [open]);
  return (
    <>
      <button
        ref={button}
        type="button"
        className="cb-more"
        aria-label={label}
        title={text.actions}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={(e) => {
          e.stopPropagation();
          setOpen(!open);
        }}
      >
        <Icon name="more" />
      </button>
      {open && (
        <div
          ref={float}
          popover="manual"
          className="cb-float"
          onClick={(e) => e.stopPropagation()}
          onKeyDown={(e) => e.key === "Tab" && close(false)}
        >
          <Menu
            label={label}
            items={items}
            onClose={() => close(true)}
            onPick={(id) => {
              close(true);
              onPick(id);
            }}
          />
        </div>
      )}
    </>
  );
}
