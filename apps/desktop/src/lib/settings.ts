/** What the user chose. Every value has a safe default, so a file from another version never stops the app. */
export const choices = {
  theme: ["system", "light", "dark"],
  text: ["small", "normal", "large", "huge"],
  contrast: ["normal", "high"],
  motion: ["system", "reduced"],
  language: ["pt-BR", "en"],
} as const;

export type Settings = { [K in keyof typeof choices]: (typeof choices)[K][number] };
export type Language = Settings["language"];

export const defaults: Settings = {
  theme: "system",
  text: "normal",
  contrast: "normal",
  motion: "system",
  language: "pt-BR",
};

/** Keeps the values it knows and gives the default for the rest. */
export function readSettings(data: unknown): Settings {
  const source = typeof data === "object" && data !== null ? (data as Record<string, unknown>) : {};
  const entries = Object.entries(choices).map(([key, allowed]) => {
    const value = source[key];
    return [key, (allowed as readonly unknown[]).includes(value) ? value : defaults[key as keyof Settings]];
  });
  return Object.fromEntries(entries) as Settings;
}

/** Puts the choices on the root element, where the kit reads them. */
export function applySettings(settings: Settings, root: HTMLElement, systemIsDark: boolean): void {
  root.lang = settings.language;
  root.dataset.theme = settings.theme === "system" ? (systemIsDark ? "dark" : "light") : settings.theme;
  root.dataset.text = settings.text;
  root.dataset.contrast = settings.contrast;
  root.dataset.motion = settings.motion;
}
