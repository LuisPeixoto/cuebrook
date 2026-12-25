import { invoke, isTauri } from "@tauri-apps/api/core";

/** The window of the app itself. The frames where the checks look at the views are not, and neither is a browser. */
export const isApp = isTauri() && window.parent === window;

/** Everything the interface asks from the core. In a browser there is no core, and a copy in memory answers. */
export interface Backend {
  loadSettings(): Promise<unknown>;
  saveSettings(settings: unknown): Promise<void>;
  /** The title bar follows the theme of the app. */
  setWindowTheme(theme: string): Promise<void>;
  selfCheckTask(): Promise<string | null>;
  finishSelfCheck(passed: boolean, report: string): Promise<void>;
}

const core: Backend = {
  async loadSettings() {
    const text = await invoke<string | null>("load_settings");
    return text === null ? null : JSON.parse(text);
  },
  saveSettings: (settings) => invoke("save_settings", { text: JSON.stringify(settings) }),
  setWindowTheme: (theme) => invoke("set_window_theme", { theme }),
  selfCheckTask: () => invoke("self_check_task"),
  finishSelfCheck: (passed, report) => invoke("finish_self_check", { passed, report }),
};

const memory: Backend = {
  loadSettings: async () => null,
  saveSettings: async () => {},
  setWindowTheme: async () => {},
  selfCheckTask: async () => null,
  finishSelfCheck: async () => {},
};

export const backend: Backend = isApp ? core : memory;
