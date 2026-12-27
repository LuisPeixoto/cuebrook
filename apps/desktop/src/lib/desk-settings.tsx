import { createContext, useContext, useMemo, type ReactNode } from "react";
import type { Settings } from "./settings.ts";
import { defaultKeys, drawKeys, type Action, type Keys } from "./shortcuts.ts";
import { useText } from "./i18n/index.tsx";

interface Choice {
  settings: Settings;
  change: (part: Partial<Settings>) => void;
}
const Context = createContext<Choice | null>(null);

export function SettingsProvider({ children, ...value }: Choice & { children: ReactNode }) {
  return <Context value={value}>{children}</Context>;
}

export function useSettings(): Choice {
  const value = useContext(Context);
  if (!value) throw new Error("There are no settings here.");
  return value;
}

/** The keys of each action, with what the person changed. */
export function useKeys(): Keys {
  const { keys } = useSettings().settings;
  return useMemo(() => ({ ...defaultKeys, ...keys }), [keys]);
}

/** The keys of an action as they are on the keyboard: "⌘ B". */
export function useKeyNames() {
  const keys = useKeys();
  const { space } = useText().shortcuts;
  return (action: Action) => drawKeys(keys[action], space).join(" ");
}

/** The foot of the window, that belongs to the open screen. The timeline goes there and never scrolls away. */
export const Foot = createContext<HTMLElement | null>(null);
