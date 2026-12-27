import { readKeys, type Keys } from "./shortcuts.ts";

/** What the user chose. Every value has a safe default, so a file from another version never stops the app. */
export const choices = {
  theme: ["light", "dark", "system"],
  text: ["small", "normal", "large", "huge"],
  contrast: ["normal", "high"],
  motion: ["system", "reduced"],
  language: ["pt-BR", "en"],
  startup: ["home", "last"],
  offline: ["no", "yes"],
  /** Notices of the system, when the window is not in front. */
  notifyDone: ["yes", "no"],
  notifyFailed: ["yes", "no"],
  /** The computer does not sleep while something is being made. */
  awake: ["yes", "no"],
  /** A passage plays by itself when someone chooses it. */
  autoplay: ["no", "yes"],
  /** New projects ask for a password. */
  protectNew: ["no", "yes"],
  /** Minutes without anyone until the projects with a password close. */
  lockAfter: ["15", "5", "60", "never"],
  /** Whether the first run was seen, to the end or not. */
  welcomed: ["no", "yes"],
} as const;

export type Settings = { [K in keyof typeof choices]: (typeof choices)[K][number] } & {
  /** The project that was open, to go back to it. */
  lastProject?: string;
  /** The model of every new transcription. Without one, the suggestion for this computer. */
  model?: string;
  /** The keys that are not the ones of the app. */
  keys?: Partial<Keys>;
  /** The look of new subtitles: a style that comes with the app, or a saved one. */
  captionStyle?: string;
  /** When the notices were last marked as read. */
  seen?: number;
};
export type Language = Settings["language"];

export const defaults: Settings = {
  theme: "system",
  text: "normal",
  contrast: "normal",
  motion: "system",
  language: "pt-BR",
  startup: "home",
  offline: "no",
  notifyDone: "yes",
  notifyFailed: "yes",
  awake: "yes",
  autoplay: "no",
  protectNew: "no",
  lockAfter: "15",
  welcomed: "no",
};

/** Keeps the values it knows and gives the default for the rest. */
export function readSettings(data: unknown): Settings {
  const source = typeof data === "object" && data !== null ? (data as Record<string, unknown>) : {};
  const entries = Object.entries(choices).map(([key, allowed]) => {
    const value = source[key];
    return [key, (allowed as readonly unknown[]).includes(value) ? value : defaults[key as keyof Settings]];
  });
  const settings = Object.fromEntries(entries) as Settings;
  if (typeof source.lastProject === "string" && /^[0-9a-f-]{36}$/.test(source.lastProject)) {
    settings.lastProject = source.lastProject;
  }
  if (typeof source.model === "string" && source.model.length <= 200) settings.model = source.model;
  if (typeof source.captionStyle === "string" && /^[\w-]{1,64}$/.test(source.captionStyle)) {
    settings.captionStyle = source.captionStyle;
  }
  const keys = readKeys(source.keys);
  if (Object.keys(keys).length) settings.keys = keys;
  if (typeof source.seen === "number" && Number.isFinite(source.seen)) settings.seen = source.seen;
  return settings;
}

/** Puts the choices on the root element, where the kit reads them. */
type Look = Pick<Settings, "language" | "theme" | "text" | "contrast" | "motion">;
export function applySettings(settings: Look, root: HTMLElement, systemIsDark: boolean): void {
  root.lang = settings.language;
  root.dataset.theme = settings.theme === "system" ? (systemIsDark ? "dark" : "light") : settings.theme;
  root.dataset.text = settings.text;
  root.dataset.contrast = settings.contrast;
  root.dataset.motion = settings.motion;
}
