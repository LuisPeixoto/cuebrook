import { useEffect, useRef } from "react";

/** The actions that have a key, in the groups of the page of shortcuts. `Mod` is ⌘ on a Mac and Ctrl elsewhere. */
export const groups = {
  play: {
    playPause: "Ctrl+Space",
    back: "Mod+ArrowLeft",
    repeat: "Mod+R",
    frameBack: "Mod+Shift+ArrowLeft",
    frameForward: "Mod+Shift+ArrowRight",
    slower: "Mod+Shift+Comma",
    faster: "Mod+Shift+Period",
  },
  review: {
    next: "Mod+ArrowDown",
    previous: "Mod+ArrowUp",
    uncertain: "F2",
    approve: "Mod+Enter",
    pending: "Mod+Shift+P",
    speaker: "Mod+1",
  },
  edit: {
    split: "Mod+B",
    join: "Mod+J",
    start: "Mod+BracketLeft",
    end: "Mod+BracketRight",
    rehear: "Mod+Shift+R",
    undo: "Mod+Z",
    redo: "Mod+Shift+Z",
  },
  app: {
    search: "Mod+K",
    find: "Mod+F",
    transcribe: "Mod+N",
    export: "Mod+E",
    tasks: "Mod+T",
    copy: "Mod+Shift+C",
  },
} as const;
type Groups = typeof groups;
export type Action = { [K in keyof Groups]: keyof Groups[K] }[keyof Groups];
export type Keys = Record<Action, string>;
export const defaultKeys = Object.assign({}, ...Object.values(groups)) as Keys;

export const onMac = typeof navigator !== "undefined" && /Mac/.test(navigator.platform);

/** Combinations that the system keeps for itself, so the app would never hear them. */
const taken = {
  mac: ["Mod+Q", "Mod+W", "Mod+H", "Mod+M", "Mod+Tab", "Mod+Space", "Mod+Shift+3", "Mod+Shift+4", "Mod+Shift+5"],
  other: ["Alt+F4", "Alt+Tab", "Mod+Alt+Delete", "Mod+Shift+Escape", "Mod+Escape"],
};
/** These belong to who writes, in every program. */
const writing = ["Mod+C", "Mod+V", "Mod+X", "Mod+A"];

const alone = new Set(["Control", "Shift", "Alt", "Meta", "AltGraph", "Dead", "Process", "CapsLock"]);
/** The combination that was pressed. It follows the place of the key for letters, so it works in any layout that has them. */
export function comboOf(event: KeyboardEvent, mac = onMac): string | null {
  // AltGr writes letters in many layouts, and arrives as Ctrl+Alt on Windows.
  if (alone.has(event.key) || event.getModifierState?.("AltGraph")) return null;
  const code = event.code.replace(/^(Key|Digit|Numpad(?=\d))/, "");
  const key = /^[a-z]$/i.test(event.key) ? event.key.toUpperCase() : code || event.key;
  const mod = mac ? event.metaKey : event.ctrlKey;
  const parts = [
    mod && "Mod",
    // On Windows and Linux, Ctrl is Mod, and a default written with Ctrl means the same.
    mac && event.ctrlKey && "Ctrl",
    event.altKey && "Alt",
    event.shiftKey && "Shift",
    key,
  ];
  return parts.filter(Boolean).join("+");
}
const same = (combo: string, mac = onMac) => (mac ? combo : combo.replace(/^Ctrl\+/, "Mod+"));

const drawings: Record<string, string> = {
  ArrowLeft: "←",
  ArrowRight: "→",
  ArrowUp: "↑",
  ArrowDown: "↓",
  Comma: ",",
  Period: ".",
  BracketLeft: "[",
  BracketRight: "]",
  Minus: "-",
  Equal: "=",
  Slash: "/",
  Semicolon: ";",
  Quote: "'",
};
/** The keys as they are drawn on a keyboard. */
export function drawKeys(combo: string, space: string, mac = onMac): string[] {
  const signs: Record<string, string> = mac
    ? { Mod: "⌘", Shift: "⇧", Alt: "⌥", Ctrl: "Ctrl" }
    : { Mod: "Ctrl", Shift: "Shift", Alt: "Alt", Ctrl: "Ctrl" };
  return combo.split("+").map((key) => (key === "Space" ? space : (signs[key] ?? drawings[key] ?? key)));
}

export type Conflict = { action: Action; with: Action } | { action: Action; with: "system" | "writing" };
/** Every action whose keys are also of another one, of the system, or of who writes. */
export function conflictsOf(keys: Keys, mac = onMac): Conflict[] {
  const seen = new Map<string, Action>();
  const found: Conflict[] = [];
  for (const [action, combo] of Object.entries(keys) as [Action, string][]) {
    const one = same(combo, mac);
    if (taken[mac ? "mac" : "other"].includes(one)) found.push({ action, with: "system" });
    else if (writing.includes(one)) found.push({ action, with: "writing" });
    else if (seen.has(one)) found.push({ action, with: seen.get(one)! });
    else seen.set(one, action);
  }
  return found;
}

/** Keeps only what is an action and looks like a combination. */
export function readKeys(data: unknown): Partial<Keys> {
  if (typeof data !== "object" || data === null) return {};
  const entries = Object.entries(data).filter(
    ([action, combo]) =>
      action in defaultKeys && typeof combo === "string" && /^((Mod|Ctrl|Alt|Shift)\+)*\w+$/.test(combo),
  );
  return Object.fromEntries(entries.map(([action, combo]) => [action, (combo as string).slice(0, 60)]));
}

export type Handlers = Partial<Record<Action, (event: KeyboardEvent) => void>>;
/** Hears the keys while a screen is there. The newest screen hears first, and what it does not know goes on. */
export function useShortcuts(keys: Keys, handlers: Handlers) {
  const latest = useRef({ keys, handlers });
  useEffect(() => {
    latest.current = { keys, handlers };
  });
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing || document.querySelector("dialog[open]")) return;
      const combo = comboOf(event);
      if (!combo) return;
      const { keys, handlers } = latest.current;
      const number = combo.match(/^Mod\+([1-9])$/)?.[1];
      const [action] = (Object.keys(handlers) as Action[]).filter(
        (one) => same(keys[one]) === combo || (one === "speaker" && number && /^Mod\+1$/.test(keys.speaker)),
      );
      if (!action) return;
      // A single key in a field is a letter that someone writes.
      const field = (event.target as HTMLElement).closest?.("input, textarea, select, [contenteditable]");
      if (field && !/^(Mod|Ctrl|Alt)\+|^F\d+$/.test(combo)) return;
      // The history of a field that is being written belongs to the field.
      if (field && (action === "undo" || action === "redo")) return;
      event.preventDefault();
      handlers[action]!(event);
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, []);
}
