import { invoke, isTauri } from "@tauri-apps/api/core";

/** Everything the interface asks from the core. In a browser there is no core, and a copy in memory answers. */
export interface Backend {
  loadSettings(): Promise<unknown>;
  saveSettings(settings: unknown): Promise<void>;
  selfCheckWanted(): Promise<boolean>;
  finishSelfCheck(passed: boolean, report: string): Promise<void>;
}

const core: Backend = {
  async loadSettings() {
    const text = await invoke<string | null>("load_settings");
    return text === null ? null : JSON.parse(text);
  },
  saveSettings: (settings) => invoke("save_settings", { text: JSON.stringify(settings) }),
  selfCheckWanted: () => invoke("self_check_wanted"),
  finishSelfCheck: (passed, report) => invoke("finish_self_check", { passed, report }),
};

const memory: Backend = {
  loadSettings: async () => null,
  saveSettings: async () => {},
  selfCheckWanted: async () => false,
  finishSelfCheck: async () => {},
};

export const backend: Backend = isTauri() && window.parent === window ? core : memory;
