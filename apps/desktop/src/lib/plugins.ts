import { invoke } from "@tauri-apps/api/core";
import type { ExportAsk, Problem, Treatment } from "./library.ts";

/** The shapes of crates/cuebrook-plugins and of the automation of the app. */
export const pluginKinds = [
  "transcription",
  "translation",
  "speakers",
  "audio",
  "export",
  "ai",
  "provider",
  "model",
] as const;
export type PluginKind = (typeof pluginKinds)[number];
export const needs = ["texts", "output", "internet", "sound"] as const;
export type Need = (typeof needs)[number];
export type Allowed = Record<Need, boolean>;
export interface Plugin {
  id: string;
  name: string;
  description: string;
  version: string;
  /** The oldest Cuebrook that it works with. */ cuebrook: string;
  author: string;
  kinds: PluginKind[];
  needs: Need[];
  /** The only addresses that it can ask for. */ hosts: string[];
  /** How its service calls the key. */ key: string | null;
  formats: { id: string; name: string; extension: string }[];
  models: string[];
  on: boolean;
  allowed: Allowed;
  /** The key of who signed it. */ signer: string | null;
  fits: boolean;
  trouble: { at: number; why: string; off: boolean } | null;
  hasKey: boolean;
}
/** A plugin of the list of the project. */
export interface Offer {
  id: string;
  name: string;
  description: string;
  version: string;
  cuebrook: string;
  author: string;
  kinds: PluginKind[];
  size: number;
}
export interface WatchPlan {
  on: boolean;
  folder: string | null;
  project: string | null;
  language: string | null;
  translate: string[];
  speakers: boolean;
  /** What to do with the sound before it is heard. */ treatment: Treatment | null;
}
export interface AutomationPlan {
  api: boolean;
  port: number;
  watch: WatchPlan;
  /** The name of the project for what comes with none. */ project: string;
  /** What to call someone without a name. */ person: string;
}
export interface Automation extends AutomationPlan {
  hasPassword: boolean;
  problem: Problem | null;
  watchProblem: Problem | null;
  /** The command of the terminal. Without a path, this copy of the app cannot have one. */
  command: { path: string | null; installed: boolean; found: boolean };
}
export interface UpdatePlan {
  /** Asks for the list once a day. */ look: boolean;
  /** Brings the components without asking. */ components: boolean;
  channel: "stable" | "preview";
}
export interface UpdatesView {
  /** This copy knows who publishes, so it can check what arrives. */ signed: boolean;
  plan: UpdatePlan;
  looked: number | null;
  app: {
    version: string;
    notes: Record<string, string>;
    /** Null when this copy cannot install it by itself. */ size: number | null;
    /** It is here, whole. */ ready: boolean;
    /** It goes in when the app closes. */ waiting: boolean;
  } | null;
  components: {
    id: string;
    name: string;
    installed: string;
    available: string | null;
    size: number;
    /** It arrived, and is used the next time. */ ready: boolean;
  }[];
}
/** What stays in the computer when the app leaves. */
export interface Keep {
  projects: boolean;
  /** Glossaries, styles, keys of the keyboard, plugins. */ choices: boolean;
  models: boolean;
  /** The keys of the services. */ keys: boolean;
}
export interface Leaving {
  parts: { projects: number; choices: number; models: number; rest: number };
  home: string;
  backup: string | null;
  /** The app can take itself away. */ itself: boolean;
  system: string;
}
export const notices = ["cuebrook", "packages", "ffmpeg", "whisper", "llama", "voices", "archivo", "twemoji"] as const;
export type Notice = (typeof notices)[number];
export type Page = "source" | "releases" | "plugins" | "command-line" | "local-api";

export interface PluginLibrary {
  readPlugins(): Promise<Plugin[]>;
  /** Null when no file was chosen. */
  installPlugin(title: string): Promise<Plugin | null>;
  turnPlugin(id: string, on: boolean): Promise<void>;
  allowPlugin(id: string, allowed: Allowed): Promise<void>;
  removePlugin(id: string): Promise<void>;
  /** An empty key takes the one that is there away. */
  setPluginKey(id: string, key: string): Promise<void>;
  /** The list as it was the last time. Null when nobody asked for it yet. */
  readOffers(ask: boolean): Promise<Offer[] | null>;
  bringPlugin(id: string): Promise<Plugin>;
  /** The names of the files that were made, or null when no folder was chosen. */
  exportWithPlugin(id: string, format: string, exports: ExportAsk[], title: string): Promise<string[] | null>;
  readAutomation(): Promise<Automation>;
  setAutomation(plan: AutomationPlan): Promise<void>;
  chooseWatchedFolder(title: string): Promise<boolean>;
  renewPassword(): Promise<void>;
  readPassword(): Promise<string>;
  setCommand(on: boolean): Promise<void>;
  openPage(page: Page): Promise<void>;
  /** The whole text of a licence that comes with the app. */
  readLicence(name: Notice): Promise<string>;
  readUpdates(): Promise<UpdatesView>;
  lookForUpdates(): Promise<void>;
  setUpdatePlan(plan: UpdatePlan): Promise<void>;
  bringUpdate(): Promise<void>;
  bringComponent(id: string): Promise<void>;
  /** Now closes the app and opens the new one. */
  installUpdate(now: boolean, on: boolean): Promise<void>;
  readLeaving(): Promise<Leaving>;
  /** The app closes, and goes. */
  uninstall(keep: Keep, backup: boolean): Promise<void>;
}

export const pluginCore: PluginLibrary = {
  readPlugins: () => invoke("read_plugins"),
  installPlugin: (title) => invoke("install_plugin", { title }),
  turnPlugin: (id, on) => invoke("turn_plugin", { id, on }),
  allowPlugin: (id, allowed) => invoke("allow_plugin", { id, allowed }),
  removePlugin: (id) => invoke("remove_plugin", { id }),
  setPluginKey: (id, key) => invoke("set_plugin_key", { id, key }),
  readOffers: (ask) => invoke("read_offers", { ask }),
  bringPlugin: (id) => invoke("bring_plugin", { id }),
  exportWithPlugin: (id, format, exports, title) => invoke("export_with_plugin", { id, format, exports, title }),
  readAutomation: () => invoke("read_automation"),
  setAutomation: (plan) => invoke("set_automation", { plan }),
  chooseWatchedFolder: (title) => invoke("choose_watched_folder", { title }),
  renewPassword: () => invoke("renew_password"),
  readPassword: () => invoke("read_password"),
  setCommand: (on) => invoke("set_command", { on }),
  openPage: (page) => invoke("open_page", { page }),
  readLicence: (name) => invoke("read_licence", { name }),
  readUpdates: () => invoke("read_updates"),
  lookForUpdates: () => invoke("look_for_updates"),
  setUpdatePlan: (plan) => invoke("set_update_plan", { plan }),
  bringUpdate: () => invoke("bring_update"),
  bringComponent: (id) => invoke("bring_component", { id }),
  installUpdate: (now, on) => invoke("install_update", { now, on }),
  readLeaving: () => invoke("read_leaving"),
  uninstall: (keep, backup) => invoke("uninstall", { keep, backup }),
};

/** It is on, and has everything that it asks for. */
export const isReady = (one: Plugin) =>
  one.on && one.fits && one.needs.every((need) => one.allowed[need]) && (!one.key || one.hasKey);

/** The name that a plugin has in the place of a model. */
export const modelOf = (one: Plugin) => `plugin:${one.id}`;

/** What a file of a model is called, also when a plugin brought it. */
export const fileName = (file: string) => file.slice(file.lastIndexOf("/") + 1);

/** Whether a version is newer than another one. */
export function isNewer(one: string, other: string) {
  const [a, b] = [one, other].map((text) => text.split(".").map(Number));
  const at = [0, 1, 2].find((place) => a[place] !== b[place]);
  return at !== undefined && a[at] > b[at];
}
