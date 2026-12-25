import { invoke } from "@tauri-apps/api/core";
import { listen as listenToCore } from "@tauri-apps/api/event";
import { isApp } from "./backend.ts";

/** The shapes the core answers with (crates/cuebrook-library and crates/cuebrook-core). */
export type TagColor = "neutral" | "red" | "blue" | "green" | "amber" | "purple";
export interface Tag {
  id: string;
  name: string;
  color: TagColor;
}
export interface Folder {
  id: string;
  parent: string | null;
  name: string;
}
export interface Project {
  id: string;
  folder: string | null;
  name: string;
  description: string;
  language: string | null;
  favorite: boolean;
  shelf: { shelf: "active" } | { shelf: "archived" } | { shelf: "bin"; since: number };
  created: number;
  changed: number;
  tags: string[];
}
export interface ProjectSummary extends Project {
  media: number;
  duration: number;
}
export interface LibraryView {
  projects: ProjectSummary[];
  folders: Folder[];
  tags: Tag[];
}
export interface AudioTrack {
  stream: number;
  codec: string;
  sampleRate: number;
  channels: number;
  bits: number | null;
  bitRate: number | null;
  language: string | null;
  title: string | null;
}
export interface Probe {
  container: string;
  duration: number | null;
  audio: AudioTrack[];
  video: { codec: string; width: number; height: number; frameRate: [number, number] | null } | null;
}
export interface Media {
  id: string;
  name: string;
  path: string;
  size: number;
  format: string;
  probe: Probe;
  chosen: string | null;
  preparation: "waiting" | "done" | "failed";
  tracks: (AudioTrack & { id: string })[];
  source: "here" | "missing" | "changed";
}
export interface ProjectView {
  project: Project;
  media: Media[];
  originals: number;
  working: number;
}
export type Check = "ready" | "choose-track" | "picture-only" | "damaged" | "protected";
export interface ImportFile {
  name: string;
  format: string;
  folder: string;
  found: { size: number; probe: Probe; check: Check; damage: "empty" | "ends-early" | "unreadable" | null } | null;
  problem: Problem | null;
}
export interface ImportView {
  folder: string | null;
  busy: boolean;
  files: ImportFile[];
  ignored: number;
  unread: number;
  cut: boolean;
}
export interface LibraryState {
  problem: Problem | null;
  hasTools: boolean;
  backups: number;
}
export interface Health {
  version: string;
  system: string;
  processor: string;
  libraryVersion: number;
  hasTools: boolean;
  projects: number;
  media: number;
  database: number;
  working: number;
  models: number;
  temporary: number;
  backups: number;
  logs: number;
  home: string;
  folders: string[];
}
export interface LogLine {
  at: number;
  level: "info" | "warning" | "error";
  module: "app" | "library" | "import" | "media" | "tasks" | "models";
  note: string;
  [value: string]: string | number;
}
export interface Hardware {
  processor: string;
  cores: number;
  memory: number;
  freeMemory: number;
  busy: number;
}
export interface Model {
  id: string;
  name: string;
  size: number;
  memory: number;
  accuracy: number;
  languages: string[] | null;
  licence: string;
  version: string;
  url: string;
  state: "absent" | "partial" | "installed" | "changed";
  bytes?: number;
  arriving: number | null;
  problem: Problem | null;
  fits: boolean;
}
export interface ModelsView {
  models: Model[];
  own: { file: string; size: number }[];
  folder: string;
  free: number;
  hardware: Hardware;
  suggested: string;
  offline: boolean;
}
export type TaskState = "waiting" | "running" | "paused" | "done" | "failed" | "cancelled";
export interface Task {
  id: string;
  media: string;
  state: TaskState;
  priority: number;
  tries: number;
  problem: string | null;
  interrupted: boolean;
  hidden: boolean;
  forgotten: boolean;
  created: number;
  started: number | null;
  finished: number | null;
  /** Up to where the text is saved, in milliseconds. */ saved: number;
  name: string;
  project: string;
  projectName: string;
  duration: number;
  model: string;
  service: string | null;
  language: string | null;
}
export interface Passage {
  from: number;
  to: number;
  text: string;
  words: { text: string; from: number; to: number; confidence: number }[];
  doubt: "low-confidence" | "repeated" | null;
}
export interface Transcript {
  task: Task;
  passages: Passage[];
}
export interface Proof {
  device: string;
  model: string;
  right: boolean;
  /** When it gave up in the middle of a task. */ fell: number | null;
  /** Milliseconds for the sample. Null when the card did not finish. */ card: number | null;
  processor: number;
}
export interface Acceleration {
  allowed: boolean;
  /** Null follows the computer. */ cores: number | null;
  automaticCores: number;
  mostCores: number;
  /** Transcriptions at once. */ tasks: number;
  mostTasks: number;
  device: { name: string; memory: number } | null;
  proofs: Proof[];
  measures: Measure[];
}
/** What a model did with the sample, the last time it was measured. */
export interface Measure {
  model: string;
  at: number;
  took: number;
  sound: number;
  /** Words wrong for each word said. */ errors: number;
  card: boolean;
}
export interface Trial {
  text: string;
  sound: number;
  took: number;
  right: boolean;
}
export interface Provider {
  id: string;
  name: string;
  hasKey: boolean;
  model: string;
  address: string;
  /** Money is in millionths of a dollar. */ limit: number;
  /** For a minute, when the service publishes it. */ price: number | null;
  spent: number;
  wordTimes: boolean;
  findsLanguage: boolean;
}
export interface Connection {
  at: number;
  host: string;
  purpose: "model" | "audio" | "key-test";
  sent: number;
}
export type TextFormat = "txt" | "srt" | "vtt";
export interface TranscribeOptions {
  model: string;
  /** An outside service, by its id. */ service: string | null;
  language: string | null;
  prompt: string;
  beam: number;
}
export interface ProjectEdit {
  name: string;
  folder: string | null;
  description: string;
  language: string | null;
  tags: string[];
}
export interface Problem {
  code: string;
  detail?: unknown;
}
export type LibraryEvent =
  | { kind: "library" }
  | { kind: "import" }
  | { kind: "preparing"; media: string; done: number }
  | { kind: "models" }
  | { kind: "arriving"; model: string; bytes: number }
  | { kind: "tasks" }
  | { kind: "transcribing"; task: string; done: number; total: number }
  | { kind: "passage"; task: string }
  | { kind: "over"; over: boolean }
  | { kind: "drop"; problem: Problem | null };

/** Everything the screens ask of the library. */
export interface Library {
  state(): Promise<LibraryState>;
  restoreBackup(): Promise<void>;
  read(): Promise<LibraryView>;
  createProject(name: string, folder: string | null): Promise<string>;
  editProject(id: string, edit: ProjectEdit): Promise<void>;
  duplicateProject(id: string, name: string): Promise<string>;
  moveProject(id: string, folder: string | null): Promise<void>;
  markFavorite(id: string, favorite: boolean): Promise<void>;
  archiveProject(id: string, archived: boolean): Promise<void>;
  binProject(id: string): Promise<void>;
  unbinProject(id: string): Promise<void>;
  removeProject(id: string): Promise<void>;
  createFolder(name: string, parent: string | null): Promise<string>;
  renameFolder(id: string, name: string): Promise<void>;
  moveFolder(id: string, to: string | null): Promise<void>;
  removeFolder(id: string): Promise<void>;
  createTag(name: string, color: TagColor): Promise<string>;
  removeTag(id: string): Promise<void>;
  readProject(id: string): Promise<ProjectView>;
  /** Opens the window of the system. Says whether something was chosen. */
  chooseMedia(folder: boolean, subfolders: boolean, title: string): Promise<boolean>;
  readImport(): Promise<ImportView>;
  cancelImport(): Promise<void>;
  acceptImport(project: string, picks: { file: number; stream: number | null }[]): Promise<string[]>;
  removeMedia(id: string): Promise<void>;
  chooseTrack(id: string, track: string): Promise<void>;
  prepareAgain(id: string): Promise<void>;
  findMedia(id: string, title: string): Promise<boolean>;
  readWaveform(id: string, from: number, to: number, width: number): Promise<[number, number][] | null>;
  readPicture(id: string): Promise<string | null>;
  readCover(id: string): Promise<string | null>;
  readHealth(): Promise<Health>;
  readLog(): Promise<LogLine[]>;
  checkLibrary(): Promise<number>;
  readReport(): Promise<string>;
  saveReport(title: string): Promise<boolean>;
  openFolder(folder: "home" | "logs"): Promise<void>;
  readModels(): Promise<ModelsView>;
  /** Transcribes a sample that ships with the app. */
  trySample(id: string): Promise<Trial>;
  /** Transcribes the sample and keeps the numbers. */
  measureModel(id: string): Promise<Measure>;
  downloadModel(id: string): Promise<void>;
  stopDownload(id: string): Promise<void>;
  removeModel(id: string): Promise<void>;
  /** Whether the file is the one that was published. */
  verifyModel(id: string): Promise<boolean>;
  importModel(title: string): Promise<boolean>;
  setOffline(offline: boolean): Promise<void>;
  readHardware(): Promise<Hardware>;
  readAcceleration(): Promise<Acceleration>;
  setTasks(tasks: number): Promise<void>;
  setAcceleration(allowed: boolean, cores: number | null): Promise<void>;
  /** The next task tries the card again. */
  forgetProofs(): Promise<void>;
  readProviders(): Promise<Provider[]>;
  saveKey(id: string, key: string): Promise<void>;
  removeKey(id: string): Promise<void>;
  setProvider(id: string, model: string, address: string, limit: number): Promise<void>;
  /** Milliseconds until the answer. */
  testProvider(id: string): Promise<number>;
  readConnections(): Promise<Connection[]>;
  readTasks(): Promise<Task[]>;
  transcribe(media: string[], options: TranscribeOptions): Promise<string[]>;
  pauseTask(id: string): Promise<void>;
  resumeTask(id: string): Promise<void>;
  cancelTask(id: string): Promise<void>;
  retryTask(id: string): Promise<void>;
  prioritizeTask(id: string, priority: number): Promise<void>;
  hideFinished(): Promise<void>;
  /** Clears the history. The transcripts stay. */
  forgetFinished(): Promise<void>;
  /** Says whether a place was chosen. */
  saveTable(name: string, text: string): Promise<boolean>;
  notify(title: string, body: string): Promise<void>;
  readTranscript(id: string): Promise<Transcript>;
  readText(id: string, format: TextFormat, times: boolean): Promise<string>;
  exportText(id: string, format: TextFormat, times: boolean, title: string): Promise<boolean>;
  listen(hear: (event: LibraryEvent) => void): () => void;
}

const core: Omit<Library, "listen"> = {
  state: () => invoke("library_state"),
  restoreBackup: () => invoke("restore_backup"),
  read: () => invoke("read_library"),
  createProject: (name, folder) => invoke("create_project", { new: { name, folder } }),
  editProject: (id, edit) => invoke("edit_project", { id, edit }),
  duplicateProject: (id, name) => invoke("duplicate_project", { id, name }),
  moveProject: (id, folder) => invoke("move_project", { id, folder }),
  markFavorite: (id, favorite) => invoke("mark_favorite", { id, favorite }),
  archiveProject: (id, archived) => invoke("archive_project", { id, archived }),
  binProject: (id) => invoke("bin_project", { id }),
  unbinProject: (id) => invoke("unbin_project", { id }),
  removeProject: (id) => invoke("remove_project", { id }),
  createFolder: (name, parent) => invoke("create_folder", { name, parent }),
  renameFolder: (id, name) => invoke("rename_folder", { id, name }),
  moveFolder: (id, to) => invoke("move_folder", { id, to }),
  removeFolder: (id) => invoke("remove_folder", { id }),
  createTag: (name, color) => invoke("create_tag", { name, color }),
  removeTag: (id) => invoke("remove_tag", { id }),
  readProject: (id) => invoke("read_project", { id }),
  chooseMedia: (folder, subfolders, title) => invoke("choose_media", { folder, subfolders, title }),
  readImport: () => invoke("read_import"),
  cancelImport: () => invoke("cancel_import"),
  acceptImport: (project, picks) => invoke("accept_import", { project, picks }),
  removeMedia: (id) => invoke("remove_media", { id }),
  chooseTrack: (id, track) => invoke("choose_track", { id, track }),
  prepareAgain: (id) => invoke("prepare_again", { id }),
  findMedia: (id, title) => invoke("find_media", { id, title }),
  readWaveform: (id, from, to, width) => invoke("read_waveform", { id, from, to, width }),
  readPicture: (id) => invoke("read_picture", { id }),
  readCover: (id) => invoke("read_cover", { id }),
  readHealth: () => invoke("read_health"),
  readLog: () => invoke("read_log"),
  checkLibrary: () => invoke("check_library"),
  readReport: () => invoke("read_report"),
  saveReport: (title) => invoke("save_report", { title }),
  openFolder: (folder) => invoke("open_folder", { folder }),
  trySample: (id) => invoke("try_sample", { id }),
  measureModel: (id) => invoke("measure_model", { id }),
  readModels: () => invoke("read_models"),
  downloadModel: (id) => invoke("download_model", { id }),
  stopDownload: (id) => invoke("stop_download", { id }),
  removeModel: (id) => invoke("remove_model", { id }),
  verifyModel: (id) => invoke("verify_model", { id }),
  importModel: (title) => invoke("import_model", { title }),
  setOffline: (offline) => invoke("set_offline", { offline }),
  readHardware: () => invoke("read_hardware"),
  readAcceleration: () => invoke("read_acceleration"),
  setTasks: (tasks) => invoke("set_tasks", { tasks }),
  setAcceleration: (allowed, cores) => invoke("set_acceleration", { allowed, cores }),
  forgetProofs: () => invoke("forget_proofs"),
  readProviders: () => invoke("read_providers"),
  saveKey: (id, key) => invoke("save_key", { id, key }),
  removeKey: (id) => invoke("remove_key", { id }),
  setProvider: (id, model, address, limit) => invoke("set_provider", { id, model, address, limit }),
  testProvider: (id) => invoke("test_provider", { id }),
  readConnections: () => invoke("read_connections"),
  readTasks: () => invoke("read_tasks"),
  transcribe: (media, options) => invoke("transcribe", { media, options, priority: 0 }),
  pauseTask: (id) => invoke("pause_task", { id }),
  resumeTask: (id) => invoke("resume_task", { id }),
  cancelTask: (id) => invoke("cancel_task", { id }),
  retryTask: (id) => invoke("retry_task", { id }),
  prioritizeTask: (id, priority) => invoke("prioritize_task", { id, priority }),
  hideFinished: () => invoke("hide_finished"),
  forgetFinished: () => invoke("forget_finished"),
  saveTable: (name, text) => invoke("save_table", { name, text }),
  notify: (title, body) => invoke("notify", { title, body }),
  readTranscript: (id) => invoke("read_transcript", { id }),
  readText: (id, format, times) => invoke("read_text", { id, format, times }),
  exportText: (id, format, times, title) => invoke("export_text", { id, format, times, title }),
};

type Subscribe = <T>(name: string, hear: (event: { payload: T }) => void) => Promise<unknown>;
/**
 * Hears the core from before the first screen until the app closes, and passes on to who is on screen. Asking the core to be heard
 * takes a moment: a screen that asked by itself could read, miss the last event during that moment, and wait for ever.
 */
export async function hearCore(subscribe: Subscribe): Promise<Library["listen"]> {
  const ears = new Set<(event: LibraryEvent) => void>();
  const tell = (event: LibraryEvent) => [...ears].forEach((hear) => hear(event));
  await Promise.all([
    subscribe<LibraryEvent>("cuebrook", (event) => tell(event.payload)),
    subscribe<boolean>("cuebrook-drag", (event) => tell({ kind: "over", over: event.payload })),
    subscribe<Problem | null>("cuebrook-drop", (event) => tell({ kind: "drop", problem: event.payload })),
  ]);
  return (hear) => {
    ears.add(hear);
    return () => ears.delete(hear);
  };
}

/** A browser and the frames of the checks have no core. An example library answers there, and is not loaded by the app. */
export async function openLibrary(query: URLSearchParams): Promise<Library> {
  if (isApp) return { ...core, listen: await hearCore(listenToCore) };
  const { sampleLibrary } = await import("./sample.ts");
  return sampleLibrary(query.has("empty"), query.get("trouble"));
}

/** What went wrong, whatever the way it arrived. */
export function problemOf(error: unknown): Problem {
  if (typeof error === "object" && error !== null && "code" in error) return error as Problem;
  return { code: "unexpected", detail: String(error) };
}
