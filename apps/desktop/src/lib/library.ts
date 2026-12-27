import { invoke } from "@tauri-apps/api/core";
import { listen as listenToCore } from "@tauri-apps/api/event";
import { isApp } from "./backend.ts";
import { pluginCore, type PluginLibrary } from "./plugins.ts";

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
/** A project with a password. While it is closed, this is all that the app knows of it. */
export interface Vault {
  project: string;
  name: string;
  media: number;
  /** When it was closed. Null while it is open. */ closed: number | null;
  size: number;
}
export interface LibraryView {
  projects: ProjectSummary[];
  folders: Folder[];
  tags: Tag[];
  vaults: Vault[];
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
  kind: "speech" | "translation" | "language" | "voices" | "sound" | "speaking" | "meaning";
  family: string;
}
export interface ModelsView {
  models: Model[];
  own: { file: string; size: number }[];
  folder: string;
  free: number;
  hardware: Hardware;
  suggested: string;
  suggestedTranslator: string;
  offline: boolean;
}
export type TaskState = "waiting" | "running" | "paused" | "done" | "failed" | "cancelled";
export interface Task {
  id: string;
  kind:
    | "transcribe"
    | "translate"
    | "rehear"
    | "render"
    | "voices"
    | "sound"
    | "dub"
    | "review"
    | "study"
    | "index"
    | "cross";
  layer: string | null;
  follows: string | null;
  spent: number;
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
  textModel: string;
  transcribes: boolean;
  translates: boolean;
  /** It answers about a text, and does not only translate. */ writes: boolean;
  address: string;
  /** Money is in millionths of a dollar. */ limit: number;
  /** For a minute, when the service publishes it. */ price: number | null;
  /** For a million letters. */ textPrice: number | null;
  spent: number;
  wordTimes: boolean;
  findsLanguage: boolean;
}
export interface Connection {
  at: number;
  host: string;
  purpose: "model" | "audio" | "text" | "key-test" | "plugin" | "plugin-file" | "update";
  sent: number;
}
/** A stretch of text that people change. What was heard stays apart. */
export interface Segment {
  /** A new paragraph starts here. */ paragraph?: boolean;
  id: string;
  from: number;
  to: number;
  text: string;
  words: { text: string; from: number; to: number; confidence: number }[];
  /** What this one translates, and the text that one had. */ source: string | null;
  sourceText: string | null;
  speaker: string | null;
  reviewed: boolean;
  locked: boolean;
  favorite: boolean;
  note: string;
  origin: "machine" | "person" | "imported";
  /** Only when it is not the one of the whole text. */ language?: string | null;
}
export interface Layer {
  id: string;
  media: string;
  kind: "transcript" | "translation" | "subtitles";
  language: string;
  source: string | null;
  name: string;
  engine: string;
  chosen: boolean;
  created: number;
}
export interface LayerView extends Layer {
  segments: number;
  reviewed: number;
  outdated: number;
  missing: number;
  task: string | null;
  state: TaskState | null;
}
export interface TextLine {
  source: Segment | null;
  segment: Segment | null;
  outdated: boolean;
  /** Terms of the glossary that did not come out as they should. */ terms: { from: string; to: string }[];
}
export interface TextView {
  layer: Layer;
  source: Layer | null;
  mediaName: string;
  project: string;
  projectName: string;
  duration: number;
  lines: TextLine[];
  undo: number;
  redo: number;
}
export type Change =
  | { what: "write"; id: string; text: string }
  | { what: "split"; id: string; at: number }
  | { what: "join"; ids: string[] }
  | { what: "time"; id: string; from: number; to: number }
  | { what: "insert"; from: number; to: number; text: string; source?: string }
  | { what: "remove"; ids: string[] }
  | { what: "mark"; ids: string[]; reviewed?: boolean; locked?: boolean; favorite?: boolean }
  | { what: "note"; id: string; note: string }
  | { what: "speaker"; ids: string[]; speaker: string | null }
  | { what: "keep"; ids: string[] }
  | { what: "write-all"; texts: [string, string][] };
export type Tone = "natural" | "formal" | "informal" | "technical";
export interface TranslateAsk {
  languages: string[];
  model: string;
  service: string | null;
  tone: Tone;
  literal: number;
  otherwise: string | null;
  name: string;
}
export type Rule = "translate" | "keep" | "prefer";
export type Category =
  | "place"
  | "official"
  | "organisation"
  | "party"
  | "institution"
  | "military"
  | "diplomacy"
  | "acronym"
  | "economy"
  | "name"
  | "other";
/** Offices change, so each one says since when, when it was checked and where. Days are `2026-12-27`. */
export interface Office {
  title: Record<string, string>;
  since: string;
  checked: string;
  source: string;
}
export interface Term {
  id: string;
  text: string;
  rule: Rule;
  translations: Record<string, string>;
  wrong: string[];
  note: string;
  category?: Category | null;
  office?: Office | null;
}
export interface Glossary {
  id: string;
  name: string;
  /** Empty is every project. */ projects: string[];
  terms: Term[];
}
export interface OpenedSubtitles {
  name: string;
  format: SubtitleFormat;
  encoding: string;
  cues: { from: number; to: number; text: string; speaker?: string }[];
  skipped: number;
  language: string | null;
}
export type Role = "interviewer" | "interviewee" | "host" | "narrator" | "guest" | "participant";
export interface Speaker {
  id: string;
  name: string;
  role: Role;
  /** From one, in the colours of the kit. */ tone: number;
}
/** How to look for the people of a recording. */
export interface VoicesAsk {
  /** Null counts them. */ people: number | null;
  /** What to call someone without a name. A number comes after it. */ name: string;
  roles: boolean;
  /** Keeps the voices, to know them in the other files of the project. */ remember: boolean;
  /** A plugin that tells the voices apart, in the place of the model. */ plugin?: string | null;
}
export interface VoicesView {
  /** Who speaks when, as it was heard. */ turns: { from: number; to: number; speaker: string }[];
  together: { from: number; to: number; first: string; second: string; interruption: boolean }[];
  changes: number;
  /** Voices of this project that are kept. */ remembered: number;
  /** The model that tells voices apart is here. */ ready: boolean;
}
/** What is done to a sound. What is null is off. */
export interface Treatment {
  /** From 1 to 100. */ noise: number | null;
  reverb: boolean;
  /** In decibels. Null is silence. */ stems: { voice: number | null; rest: number | null } | null;
  silence: { over: number; rest: number } | null;
  /** In LUFS. */ loudness: number | null;
  gain: number | null;
  equalizer: number[] | null;
  speed: number | null;
  /** In half tones. */ pitch: number | null;
  channels: "keep" | "mono" | "stereo";
  /** Stretches of the original that a person took out. */ cuts: [number, number][];
  /** A plugin that hears the sound before everything else. */ plugin?: string | null;
}
export interface SoundChoice {
  treatment: Treatment;
  /** The text is made from the treated sound. */ beforeText: boolean;
}
export interface SoundLevel {
  peak: number;
  loudness: number | null;
}
/** Where each moment of a treated sound is in the original. */
export interface TimeMap {
  pieces: { from: number; to: number; at: number }[];
  /** In thousandths. */ speed: number;
}
export interface SoundView {
  choice: SoundChoice;
  heard: {
    level: SoundLevel;
    silences: [number, number][];
    speech: [number, number][];
    noises: { kind: string; places: [number, number][]; hertz?: number }[];
  } | null;
  treated: { treatment: Treatment; map: TimeMap; level: SoundLevel } | null;
  treatedLength: number | null;
  channels: number;
  saved: { id: string; name: string; treatment: Treatment }[];
  /** The model that separates a voice is here. */ separates: boolean;
}
/** Which model reads a text: one of this computer, or a service. */
export interface Mind {
  model: string;
  service: string | null;
}
export type Fix = "grammar" | "punctuation" | "word" | "name" | "incomplete" | "paragraph" | "filler" | "repetition";
export type Verdict = "open" | "accepted" | "rejected";
export interface Suggestion {
  id: string;
  segment: string;
  fix: Fix;
  before: string;
  /** The glossary that knows a name, or the milliseconds of a pause. */ detail: string;
  verdict: Verdict;
  from: number;
  to: number;
  parts: { text: string; after: string | null }[];
}
export interface ReviewView {
  suggestions: Suggestion[];
  asked: { fixes: Fix[]; mind: Mind | null } | null;
  /** By passage, for the ones that changed. */ before: Record<string, string>;
}
export type StudyPart = "summary" | "context" | "minutes" | "idioms";
export interface Linked {
  text: string;
  segment: string;
  from: number;
}
interface Made {
  engine: string;
  language: string;
  /** The text changed after it. */ old: boolean;
}
export interface AnalysisView {
  layer: string;
  language: string;
  summary:
    | (Made & {
        facts: Linked[];
        short: number[];
        medium: number[];
        titles: string[];
        chapters: { title: string; about: string; segment: string; from: number; to: number }[];
        quotes: string[];
        topics: [string, number][];
      })
    | null;
  minutes: (Made & { decisions: Linked[]; next: Linked[] }) | null;
  pairs: { question: string; answer: string }[];
  lines: { segment: string; from: number; to: number; speaker: string | null; text: string; note: string }[];
}
export type Speech = "narration" | "direct" | "quote" | "question" | "answer" | "comment";
export interface ContextView {
  layer: string;
  language: string;
  names: { name: string; category: Category; times: number; glossary: string | null; office: Office | null }[];
  lines: {
    segment: string;
    from: number;
    speech: Speech | null;
    bits: { text: string; category: Category | null }[];
  }[];
  doubts: { heard: string; name: string; glossary: string; segments: string[]; from: number; to: number }[];
  /** Null when no model was asked yet. */ engine: string | null;
  old: boolean;
}
export type Grade = "low" | "middle" | "high";
export interface CrossView {
  second: string;
  third: string;
  lines: Record<
    string,
    {
      text: string;
      better: string | null;
      writing: number;
      grade: Grade | null;
      note: string;
      betterGrade: Grade | null;
    }
  >;
}
export interface NearView {
  layer: string;
  segment: string;
  from: number;
  to: number;
  text: string;
  speaker: string | null;
  language: string;
  reviewed: boolean;
  media: string;
  mediaName: string;
  project: string;
  projectName: string;
  near: "very" | "near" | "related";
}
/** Which sound of a file. The treated one has a time of its own, and a dubbing has the one of the original. */
export type SoundCopy = { of: "original" } | { of: "treated" } | { of: "dub"; layer: string };
export type DubState = "original" | "waiting" | "fits" | "faster" | "long" | "over";
export interface DubChoice {
  /** By speaker, and the empty name is who has none. Null keeps the original voice. */ voices: Record<
    string,
    string | null
  >;
  /** In decibels. */ original: number;
  rest: number;
  /** The music goes down while someone speaks. */ duck: boolean;
  /** Voice and music apart. */ separate: boolean;
  /** How much faster a line can be without asking, in percent. */ faster: number;
  /** Texts only for the dubbing. */ texts: Record<string, string>;
  accepted: Record<string, "faster" | "over">;
}
export interface DubLine {
  segment: string;
  from: number;
  to: number;
  /** Until where it can go: the pause after it is its own. */ room: number;
  speaker: string | null;
  text: string;
  ownText: boolean;
  voice: string | null;
  state: DubState;
  /** How long the voice takes by itself. */ natural: number | null;
  length: number | null;
  /** In thousandths. */ speed: number | null;
  /** Numbers that the voice can say wrong. */ doubtful: boolean;
}
export interface DubView {
  choice: DubChoice;
  lines: DubLine[];
  /** The voice of each speaker, with the ones that were given by turn. */ voices: Record<string, string | null>;
  ready: string[];
  /** The voice speaks this language. */ speaks: boolean;
  installed: boolean;
  separates: boolean;
  /** The mixed sound is there, and it is of what is here now. */ mixed: boolean;
}
export type SoundFile = "flac" | "wav" | "mp3";
export type SoundFrom = "microphone" | "computer";
export interface SoundDevice {
  id: string;
  name: string;
  from: SoundFrom;
  /** The one that the system uses. */ default: boolean;
}
export interface Wanted {
  /** Empty is the one that the system uses. */ id: string;
  from: SoundFrom;
  /** In decibels. */ gain: number;
}
export interface LiveChoice {
  model: string;
  language: string | null;
  prompt: string;
  /** In milliseconds. */ interval: number;
  to: string | null;
  translator: string | null;
  people: boolean;
}
export interface RecordAsk {
  title: string;
  project: string;
  sources: Wanted[];
  stereo: boolean;
  /** 24 bits, and not 16. */ fine: boolean;
  /** Pauses after this much silence, in milliseconds. */ pauseAfter: number | null;
  live: LiveChoice | null;
  /** What to transcribe with when it ends. */ after: TranscribeOptions | null;
  /** Reduces the noise in a copy before that. */ clean: boolean;
  names: { all: string; microphone: string; computer: string; person: string };
}
export interface Mark {
  at: number;
  note: string;
}
export interface LiveLine {
  from: number;
  to: number;
  text: string;
  /** By number, in the order in which they spoke. */ who: number | null;
  translation: string | null;
}
export interface RecordingView {
  title: string;
  project: string;
  sources: SoundFrom[];
  live: LiveChoice | null;
  beat: {
    /** How long it is, without the pauses. */ at: number;
    paused: boolean;
    /** It paused by itself, and goes on when someone speaks. */ waiting: boolean;
    /** The highest of each channel of each source, in decibels. */ levels: number[][];
    /** The sources that left. */ lost: number[];
    /** It could not write any more. */ failed: boolean;
  };
  marks: Mark[];
  /** The ones after the number that was asked. */ lines: LiveLine[];
  count: number;
  /** What is being said now. */ now: LiveLine | null;
  language: string | null;
  /** How late the text is, in milliseconds. */ behind: number;
  textProblem: Problem | null;
}
/** A recording that a fall left behind. */
export interface LeftRecording {
  id: string;
  title: string;
  started: number;
  length: number;
  lines: number;
  project: string | null;
}
export interface Query {
  text: string;
  case: boolean;
  whole: boolean;
  similar: boolean;
}
/** Where to look: a text, the texts of a project, or everything. */
export type Where = { in: "layer" | "project"; id: string } | { in: "everything" };
export interface Match {
  segment: Segment;
  layer: string;
  kind: Layer["kind"];
  language: string;
  media: string;
  mediaName: string;
  project: string;
  projectName: string;
  pieces: { text: string; hit: boolean }[];
}
/** A file that was found by its name. */
export interface NamedFile {
  media: string;
  name: string;
  project: string;
  projectName: string;
  duration: number | null;
}
export interface Edit {
  id: number;
  at: number;
  what: string;
  before: Segment[];
  after: Segment[];
  undone: boolean;
}
export interface Difference {
  id: string;
  from: number;
  before: string | null;
  after: string | null;
}
/** One of the transcripts that are compared. */
export interface ResultView {
  layer: string;
  service: string | null;
  model: string;
  language: string;
  chosen: boolean;
  /** How long the work took. */ took: number | null;
  /** The mean of its words, from 0 to 1. */ sure: number | null;
  /** Places where it says something else than most. */ alone: number;
  /** Names of the glossary that are in it. */ names: number;
}
/** A place where the transcripts do not say the same. */
export interface Dispute {
  from: number;
  to: number;
  before: string;
  /** What each one says. Empty is nothing. */ said: string[];
  /** The first one that says what most say. */ most: number | null;
  matter: "name" | "number" | "other";
}
export interface Comparison {
  results: ResultView[];
  disputes: Dispute[];
  names: number;
}
export type FileFormat = SubtitleFormat | "docx" | "pdf" | "xlsx";
export type VideoCodec = "h264" | "hevc" | "av1";
export type Container = "mp4" | "mkv" | "mp3" | "wav";
export type How = "none" | "soft" | "burned" | "bilingual";
/** What the picture of a file is, and what writes video in this computer. */
export interface VideoView {
  codec: string;
  width: number;
  height: number;
  rate: [number, number];
  bitRate: number | null;
  hdr: boolean;
  copiesMp4: boolean;
  encoders: { codec: VideoCodec; name: string; hardware: boolean }[];
  folder: string | null;
  free: number | null;
  /** The translations with a dubbing ready. */ dubs: string[];
  /** Files of sound that the person added. */ extras: { name: string; duration: number | null }[];
}
export interface RenderAsk {
  media: string;
  container: Container;
  how: How;
  languages: { text: string; title: string }[];
  beside: string | null;
  /** Null keeps the picture as it is, when nothing is drawn over it. */ codec: VideoCodec | null;
  height: number | null;
  rate: [number, number] | null;
  quality: "low" | "medium" | "high";
  bitRate: number | null;
  hardware: boolean;
  sound: { stream?: number; extra?: number; dub?: string; language: string; title: string }[];
  name: string;
}
/** Milliseconds of work for each second of video, and bits in a second of the file. */
export interface VideoSample {
  pace: number;
  bitRate: number;
}
/** What makes a subtitle easy to read. */
export interface Rules {
  line: number;
  lines: number;
  speed: number;
  shortest: number;
  longest: number;
  gap: number;
  split: boolean;
  meaning: boolean;
  pauses: boolean;
  overlaps: boolean;
}
/** How a subtitle looks. Sizes are in pixels of a picture with 1080 lines. */
export interface Style {
  font: string;
  size: number;
  bold: boolean;
  italic: boolean;
  side: "left" | "center" | "right";
  color: string;
  opacity: number;
  outline: number;
  outlineColor: string;
  shadow: number;
  background: string | null;
  backgroundOpacity: number;
  spacing: number;
  lineHeight: number;
  spot: "top" | "middle" | "bottom";
  margin: number;
  sides: number;
  mode: "sentence" | "word" | "highlight";
  highlight: string;
  animation: "none" | "fade" | "rise" | "pop";
  entrance: number;
  bySpeaker: boolean;
}
export interface StyleView {
  id: string;
  name: string;
  style: Style;
}
export type Fault = "fast" | "line" | "lines" | "short" | "long" | "gap" | "overlap";
export interface Warning {
  id: string;
  fault: Fault;
  value: number;
  /** It can be solved without changing the words. */ simple: boolean;
}
export interface CaptionView {
  layer: Layer;
  /** The text they were made from. */ text: Layer;
  rules: Rules;
  style: Style;
  cues: Segment[];
  warnings: Warning[];
  /** Passages of the text that changed after. */ behind: number;
  mediaName: string;
  duration: number;
  undo: number;
  redo: number;
}
export interface CaptionState {
  text: string;
  layer: string | null;
  language: string;
  cues: number;
  warnings: number;
}
export interface Solution {
  from: number;
  to: number;
  text: string;
  speed: number;
}
/** A drawing of the core, and where it goes in the picture. */
export interface Drawn {
  x: number;
  y: number;
  width: number;
  height: number;
  image: string;
}
/** What goes in the files of an export, and how. */
export interface ExportHow {
  times: boolean;
  speakers: boolean;
  from?: number | null;
  to?: number | null;
  only?: string[];
  /** Start, end, speaker, text and the text beside, for a table. */ columns?: string[];
}
export interface Batch extends ExportHow {
  verbatim?: boolean;
  layers: string[];
  formats: FileFormat[];
  name: string;
  folders: boolean;
  both: boolean;
}
export type Contents = "texts" | "sound" | "everything";
export interface Arrived {
  project: string;
  name: string;
  media: number;
  converted: boolean;
}
export interface Backups {
  plan: { folder: string | null; daily: boolean; keep: number };
  list: { name: string; at: number; size: number }[];
}
export type SubtitleFormat = "srt" | "vtt" | "ass" | "ssa" | "sbv" | "txt" | "csv" | "json";
export interface ExportAsk {
  layer: string;
  beside: string | null;
  format: FileFormat;
  times: boolean;
  speakers?: boolean;
  /** Only what is between these moments. */ from?: number | null;
  to?: number | null;
  only?: string[];
  columns?: string[];
  /** What was heard, with nothing that was changed. */ verbatim?: boolean;
}
/** What a project chose for each step. */
export interface Choices {
  /** Names and terms to expect in every recording of the project. */ expected?: string;
  languages?: string[];
  translator?: { model: string; service: string | null };
  tone?: Tone;
  literal?: number;
  /** What people wrote about the project. */ notes?: string;
}
export type TextFormat = "txt" | "srt" | "vtt";
export interface TranscribeOptions {
  model: string;
  /** An outside service, by its id. */ service: string | null;
  language: string | null;
  prompt: string;
  beam: number;
  /** Makes the subtitles too, in this look. */ captions?: Style | null;
  /** Finds who speaks too. */ voices?: VoicesAsk | null;
  /** The file has more than one language: these, or any when there are none. */ many?: string[] | null;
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
  | { kind: "updates" }
  | { kind: "import" }
  | { kind: "preparing"; media: string; done: number }
  | { kind: "recording" }
  | { kind: "said" }
  | { kind: "closing" }
  | { kind: "models" }
  | { kind: "arriving"; model: string; bytes: number }
  | { kind: "tasks" }
  | { kind: "transcribing"; task: string; done: number; total: number }
  | { kind: "passage"; task: string }
  | { kind: "text"; layer: string }
  | {
      kind: "sound";
      media: string;
      copy: SoundCopy;
      at: number;
      playing: boolean;
      /** No sound card answered. */ silent?: boolean;
    }
  | { kind: "over"; over: boolean }
  | { kind: "drop"; problem: Problem | null };

/** Everything the screens ask of the library. */
export interface FoundModels {
  folder: string;
  models: string[];
  size: number;
}
export interface Library extends PluginLibrary {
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
  readMedia(id: string): Promise<Media & { project: string }>;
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
  /** Models that are already in this computer. With a title, in the folder that the person chooses. */
  findModels(title: string | null): Promise<FoundModels | null>;
  /** Copies what was found. Says which ones. */
  bringModels(): Promise<string[]>;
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
  setProvider(id: string, model: string, textModel: string, address: string, limit: number): Promise<void>;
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
  keepAwake(on: boolean): Promise<void>;
  readTranscript(id: string): Promise<Transcript>;
  readText(ask: ExportAsk): Promise<string>;
  /** Says whether a place was chosen. */
  exportText(ask: ExportAsk, name: string, title: string): Promise<boolean>;
  readLayers(media: string): Promise<LayerView[]>;
  readLayer(id: string): Promise<TextView>;
  mainLayer(media: string): Promise<string | null>;
  changeText(layer: string, change: Change): Promise<void>;
  /** Says what was undone, or null when there was nothing. */
  undoText(layer: string, redo: boolean): Promise<string | null>;
  chooseLayer(id: string): Promise<void>;
  renameLayer(id: string, name: string): Promise<void>;
  removeLayer(id: string): Promise<void>;
  translate(media: string[], ask: TranslateAsk): Promise<string[]>;
  translateAfter(task: string, ask: TranslateAsk): Promise<string[]>;
  translateAgain(layer: string, only: string[]): Promise<string>;
  readGlossaries(): Promise<Glossary[]>;
  saveGlossary(glossary: Glossary): Promise<void>;
  removeGlossary(id: string): Promise<void>;
  importTerms(id: string, title: string): Promise<number | null>;
  readChoices(project: string): Promise<Choices>;
  setChoices(project: string, choices: Choices): Promise<void>;
  openSubtitles(title: string): Promise<boolean>;
  openedSubtitles(): Promise<OpenedSubtitles | null>;
  keepSubtitles(project: string, media: string | null, language: string): Promise<{ media: string; layer: string }>;
  convertSubtitles(format: SubtitleFormat, title: string): Promise<boolean>;
  /** Plays from a moment until another one or the end. Where it is comes by the events of kind "sound". */
  playSound(media: string, from: number, until: number | null, speed: number, copy: SoundCopy): Promise<void>;
  pauseSound(): Promise<void>;
  readSpeakers(media: string): Promise<Speaker[]>;
  newSpeaker(media: string, name: string): Promise<string>;
  saveSpeaker(media: string, speaker: Speaker): Promise<void>;
  /** What one said becomes of the other, and the first one leaves. */
  mergeSpeakers(media: string, from: string, into: string): Promise<void>;
  /** The choices go to the first one. */ compareTranscripts(media: string, layers: string[]): Promise<Comparison>;
  /** Each choice is the number of the place and the one of the result. Says how many passages changed. */
  settleTranscripts(media: string, layers: string[], choices: [number, number][]): Promise<number>;
  readVoices(media: string): Promise<VoicesView>;
  readDevices(): Promise<SoundDevice[]>;
  /** Listens without keeping anything. With none, it stops. */ trySources(sources: Wanted[]): Promise<void>;
  readLevels(): Promise<number[][]>;
  startRecording(ask: RecordAsk): Promise<void>;
  /** `after` is how many lines who asks already has. */ readRecording(after: number): Promise<RecordingView | null>;
  pauseRecording(paused: boolean): Promise<void>;
  setRecordingGain(source: number, gain: number): Promise<void>;
  markRecording(at: number | null, note: string): Promise<void>;
  /** Gives back the file that it became. */ finishRecording(): Promise<string>;
  dropRecording(): Promise<void>;
  /** Takes a recording out of its project, with the file that the app made. */ eraseRecording(
    media: string,
  ): Promise<void>;
  readLeftRecordings(): Promise<LeftRecording[]>;
  recoverRecording(id: string, project: string): Promise<string>;
  forgetRecording(id: string): Promise<void>;
  openCaptions(title: string): Promise<void>;
  closeCaptions(): Promise<void>;
  dragCaptions(): Promise<void>;
  nudgeCaptions(x: number, y: number): Promise<void>;
  fitCaptions(height: number): Promise<void>;
  showMain(): Promise<void>;
  reviewText(layer: string, ask: { fixes: Fix[]; mind: Mind | null }): Promise<string>;
  readReview(layer: string): Promise<ReviewView>;
  /** Says how many were about a text that is not there any more. */ judgeSuggestions(
    layer: string,
    ids: string[],
    verdict: Verdict,
  ): Promise<number>;
  studyText(layer: string, ask: { parts: StudyPart[]; mind: Mind; language: string }): Promise<string>;
  /** Null when the file has no text. */ readAnalysis(media: string): Promise<AnalysisView | null>;
  /** The name in the project. The file keeps its own. */ renameMedia(media: string, name: string): Promise<void>;
  readContext(media: string): Promise<ContextView | null>;
  useName(layer: string, heard: string, name: string): Promise<number>;
  keepName(layer: string, heard: string): Promise<void>;
  /** Null when nobody looked for them. */ readIdioms(
    layer: string,
  ): Promise<{ segment: string; said: string; literal: string; meaning: string }[] | null>;
  crossReview(layer: string, ask: { second: Mind; third: Mind; language: string }): Promise<string>;
  readCross(layer: string): Promise<CrossView | null>;
  readUneven(project: string, language: string): Promise<{ word: string; ways: [string, number][] }[]>;
  readReadyGlossary(): Promise<{ terms: number; made: string; there: string | null }>;
  addReadyGlossary(name: string): Promise<string>;
  findMeaning(text: string): Promise<NearView[]>;
  readIndex(): Promise<{ texts: number; ready: number; bytes: number }>;
  updateIndex(): Promise<string[]>;
  /** A subject, and the milliseconds of the files that speak of it. */ readThemes(): Promise<[string, number][]>;
  readSearches(): Promise<string[]>;
  saveSearch(text: string): Promise<void>;
  removeSearch(text: string): Promise<void>;
  readDub(media: string, layer: string): Promise<DubView>;
  setDub(layer: string, choice: DubChoice): Promise<void>;
  /** Says the lines that are missing, or these again, and mixes everything. */ makeDub(
    layer: string,
    only: string[],
  ): Promise<string>;
  /** Null when no place was chosen. */ saveDub(
    layer: string,
    kind: SoundFile,
    name: string,
    title: string,
  ): Promise<string | null>;
  readSound(media: string): Promise<SoundView>;
  setSound(media: string, choice: SoundChoice): Promise<void>;
  listenToSound(media: string): Promise<string>;
  treatSound(media: string): Promise<string>;
  dropTreated(media: string): Promise<void>;
  /** Writes stretches of the original. Says how many files are on their way, and none when no place was chosen. */
  saveSound(
    media: string,
    treatment: Treatment,
    parts: [number, number][],
    kind: SoundFile,
    title: string,
  ): Promise<number>;
  saveTreatment(name: string, treatment: Treatment): Promise<void>;
  removeTreatment(id: string): Promise<void>;
  readTreatedWaveform(id: string, from: number, to: number, width: number): Promise<[number, number][]>;
  findSpeakers(layer: string, ask: VoicesAsk): Promise<string>;
  forgetVoices(project: string): Promise<void>;
  findText(where: Where, query: Query): Promise<Match[]>;
  findFiles(text: string): Promise<NamedFile[]>;
  /** Says how many passages changed. */
  replaceText(query: Query, text: string, segments: [string, string][]): Promise<number>;
  readEdits(layer: string): Promise<Edit[]>;
  /** Before, null is what the engine heard. After, null is now. */
  readDifferences(layer: string, before: number | null, after: number | null): Promise<Difference[]>;
  restoreText(layer: string, edit: number | null, only: string | null): Promise<void>;
  hearAgain(layer: string, ids: string[], options: TranscribeOptions): Promise<string>;
  alignWords(layer: string, ids: string[], options: TranscribeOptions): Promise<string>;
  /** The passages that are not in the language of the text. */
  otherLanguages(layer: string): Promise<[string, string][]>;
  batchNames(batch: Batch): Promise<string[]>;
  /** Says how many files were written, or null when no folder was chosen. */
  exportBatch(batch: Batch, title: string, show: boolean): Promise<number | null>;
  shareSizes(project: string): Promise<Record<Contents, number>>;
  shareProject(project: string, contents: Contents, password: string | null, title: string): Promise<boolean>;
  /** With a password, it is the file that was chosen before and asked for one. */
  bringProject(title: string, originalsTitle: string, password: string | null): Promise<Arrived | null>;
  protectProject(id: string, password: string): Promise<void>;
  changePassword(id: string, old: string, password: string): Promise<void>;
  unprotectProject(id: string, password: string): Promise<void>;
  closeProject(id: string): Promise<void>;
  openProject(id: string, password: string): Promise<void>;
  removeClosed(id: string): Promise<void>;
  /** Says how many are in use, and stay open. */
  closeProtected(): Promise<number>;
  readBackups(): Promise<Backups>;
  setBackupPlan(daily: boolean, keep: number): Promise<void>;
  chooseBackupFolder(title: string): Promise<boolean>;
  backUp(): Promise<string>;
  restoreFromBackup(name: string): Promise<void>;
  /** One for each text. Says the ones that are there when there are some. */
  makeCaptions(text: string, style: Style | null): Promise<string>;
  captionStates(media: string): Promise<CaptionState[]>;
  readCaptions(id: string): Promise<CaptionView>;
  /** Says how many stretches were left alone, because a person had worked there. */
  followText(id: string, force: boolean): Promise<number>;
  keepCaptions(id: string): Promise<void>;
  setRules(id: string, rules: Rules, again: boolean): Promise<void>;
  /** An empty list is every warning. Says how many were solved. */
  fixCaptions(id: string, only: [string, Fault][]): Promise<number>;
  readSolution(id: string, cue: string, fault: Fault): Promise<Solution | null>;
  acceptCaption(id: string, cue: string, fault: Fault): Promise<void>;
  setStyle(id: string, style: Style, every: boolean): Promise<void>;
  readStyles(): Promise<{ ready: StyleView[]; own: StyleView[] }>;
  saveStyle(id: string, name: string, style: Style): Promise<void>;
  removeStyle(id: string): Promise<void>;
  readFonts(): Promise<string[]>;
  drawCaption(
    id: string,
    beside: string | null,
    style: Style | null,
    at: number,
    width: number,
    height: number,
  ): Promise<Drawn | null>;
  drawSample(
    text: string,
    language: string,
    style: Style,
    at: number,
    width: number,
    height: number,
  ): Promise<Drawn | null>;
  readVideo(media: string): Promise<VideoView>;
  chooseVideoFolder(title: string): Promise<boolean>;
  openVideoFolder(): Promise<void>;
  chooseSound(media: string, title: string): Promise<boolean>;
  /** One task for each file. */
  renderVideo(ask: RenderAsk): Promise<string[]>;
  renderSample(ask: RenderAsk, at: number): Promise<VideoSample>;
  /** The address of the last piece that was made to be watched. */
  sampleAddress(turn: number): string | null;
  /** The address of the video, for the window to play. Null where there is no core. */
  filmAddress(media: string): string | null;
  /** False where the window has nothing that plays a video, and only the light preview is left. */
  playsFilms(): boolean;
  /** The address of a picture of the light preview. */
  frameAddress(media: string, at: number): string | null;
  listen(hear: (event: LibraryEvent) => void): () => void;
}

declare global {
  interface Window {
    /** Only on Linux: where the films are. Nothing in it is that this package does not play them. */
    cuebrookFilms?: string;
  }
}

/** The webview of Windows has no addresses of its own, so there it is a name that never leaves the computer. */
const films = /Windows/.test(typeof navigator === "undefined" ? "" : navigator.userAgent)
  ? "http://cuebrook.localhost"
  : "cuebrook://localhost";
/** What plays a video on Linux only reads addresses of the web, so the app says one of this computer. */
const played = () => (typeof window === "undefined" ? undefined : window.cuebrookFilms) ?? films;

const core: Omit<Library, "listen"> = {
  ...pluginCore,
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
  readMedia: (id) => invoke("read_media", { id }),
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
  findModels: (title) => invoke("find_models", { title }),
  bringModels: () => invoke("bring_models"),
  setOffline: (offline) => invoke("set_offline", { offline }),
  readHardware: () => invoke("read_hardware"),
  readAcceleration: () => invoke("read_acceleration"),
  setTasks: (tasks) => invoke("set_tasks", { tasks }),
  setAcceleration: (allowed, cores) => invoke("set_acceleration", { allowed, cores }),
  forgetProofs: () => invoke("forget_proofs"),
  readProviders: () => invoke("read_providers"),
  saveKey: (id, key) => invoke("save_key", { id, key }),
  removeKey: (id) => invoke("remove_key", { id }),
  setProvider: (id, model, textModel, address, limit) =>
    invoke("set_provider", { id, model, textModel, address, limit }),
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
  keepAwake: (on) => invoke("keep_awake", { on }),
  notify: (title, body) => invoke("notify", { title, body }),
  readTranscript: (id) => invoke("read_transcript", { id }),
  readText: (ask) => invoke("read_text", { export: ask }),
  exportText: (ask, name, title) => invoke("export_text", { export: ask, name, title }),
  readLayers: (media) => invoke("read_layers", { media }),
  readLayer: (id) => invoke("read_layer", { id }),
  mainLayer: (media) => invoke("main_layer", { media }),
  changeText: (layer, change) => invoke("change_text", { layer, change }),
  undoText: (layer, redo) => invoke("undo_text", { layer, redo }),
  chooseLayer: (id) => invoke("choose_layer", { id }),
  renameLayer: (id, name) => invoke("rename_layer", { id, name }),
  removeLayer: (id) => invoke("remove_layer", { id }),
  translate: (media, ask) => invoke("translate", { media, ask }),
  translateAfter: (task, ask) => invoke("translate_after", { task, ask }),
  translateAgain: (layer, only) => invoke("translate_again", { layer, only }),
  readGlossaries: () => invoke("read_glossaries"),
  saveGlossary: (glossary) => invoke("save_glossary", { glossary }),
  removeGlossary: (id) => invoke("remove_glossary", { id }),
  importTerms: (id, title) => invoke("import_terms", { id, title }),
  readChoices: (project) => invoke("read_choices", { project }),
  setChoices: (project, choices) => invoke("set_choices", { project, choices }),
  openSubtitles: (title) => invoke("open_subtitles", { title }),
  openedSubtitles: () => invoke("opened_subtitles"),
  keepSubtitles: (project, media, language) => invoke("keep_subtitles", { project, media, language }),
  convertSubtitles: (format, title) => invoke("convert_subtitles", { format, title }),
  playSound: (media, from, until, speed, copy) =>
    invoke("play_sound", {
      play: { media, copy, from: Math.round(from), until: until === null ? null : Math.round(until), speed },
    }),
  pauseSound: () => invoke("pause_sound"),
  readSpeakers: (media) => invoke("read_speakers", { media }),
  newSpeaker: (media, name) => invoke("new_speaker", { media, name }),
  saveSpeaker: (media, speaker) => invoke("save_speaker", { media, speaker }),
  mergeSpeakers: (media, from, into) => invoke("merge_speakers", { media, from, into }),
  compareTranscripts: (media, layers) => invoke("compare_transcripts", { media, layers }),
  settleTranscripts: (media, layers, choices) => invoke("settle_transcripts", { media, layers, choices }),
  readVoices: (media) => invoke("read_voices", { media }),
  readDevices: () => invoke("read_devices"),
  trySources: (sources) => invoke("try_sources", { sources }),
  readLevels: () => invoke("read_levels"),
  startRecording: (ask) => invoke("start_recording", { ask }),
  readRecording: (after) => invoke("read_recording", { after }),
  pauseRecording: (paused) => invoke("pause_recording", { paused }),
  setRecordingGain: (source, gain) => invoke("set_recording_gain", { source, gain }),
  markRecording: (at, note) => invoke("mark_recording", { at, note }),
  finishRecording: () => invoke("finish_recording"),
  dropRecording: () => invoke("drop_recording"),
  eraseRecording: (media) => invoke("erase_recording", { media }),
  readLeftRecordings: () => invoke("read_left_recordings"),
  recoverRecording: (id, project) => invoke("recover_recording", { id, project }),
  forgetRecording: (id) => invoke("forget_recording", { id }),
  openCaptions: (title) => invoke("open_captions", { title }),
  closeCaptions: () => invoke("close_captions"),
  dragCaptions: () => invoke("drag_captions"),
  nudgeCaptions: (x, y) => invoke("nudge_captions", { x, y }),
  fitCaptions: (height) => invoke("fit_captions", { height }),
  showMain: () => invoke("show_main"),
  reviewText: (layer, ask) => invoke("review_text", { layer, ask }),
  readReview: (layer) => invoke("read_review", { layer }),
  judgeSuggestions: (layer, ids, verdict) => invoke("judge_suggestions", { layer, ids, verdict }),
  studyText: (layer, ask) => invoke("study_text", { layer, ask }),
  readAnalysis: (media) => invoke("read_analysis", { media }),
  renameMedia: (media, name) => invoke("rename_media", { media, name }),
  readContext: (media) => invoke("read_context", { media }),
  useName: (layer, heard, name) => invoke("use_name", { layer, heard, name }),
  keepName: (layer, heard) => invoke("keep_name", { layer, heard }),
  readIdioms: (layer) => invoke("read_idioms", { layer }),
  crossReview: (layer, ask) => invoke("cross_review", { layer, ask }),
  readCross: (layer) => invoke("read_cross", { layer }),
  readUneven: (project, language) => invoke("read_uneven", { project, language }),
  readReadyGlossary: () => invoke("read_ready_glossary"),
  addReadyGlossary: (name) => invoke("add_ready_glossary", { name }),
  findMeaning: (text) => invoke("find_meaning", { text }),
  readIndex: () => invoke("read_index"),
  updateIndex: () => invoke("update_index"),
  readThemes: () => invoke("read_themes"),
  readSearches: () => invoke("read_searches"),
  saveSearch: (text) => invoke("save_search", { text }),
  removeSearch: (text) => invoke("remove_search", { text }),
  readDub: (media, layer) => invoke("read_dub", { media, layer }),
  setDub: (layer, choice) => invoke("set_dub", { layer, choice }),
  makeDub: (layer, only) => invoke("make_dub", { layer, only }),
  saveDub: (layer, kind, name, title) => invoke("save_dub", { layer, kind, name, title }),
  readSound: (media) => invoke("read_sound", { media }),
  setSound: (media, choice) => invoke("set_sound", { media, choice }),
  listenToSound: (media) => invoke("listen_to_sound", { media }),
  treatSound: (media) => invoke("treat_sound", { media }),
  dropTreated: (media) => invoke("drop_treated", { media }),
  saveSound: (media, treatment, parts, kind, title) => invoke("save_sound", { media, treatment, parts, kind, title }),
  saveTreatment: (name, treatment) => invoke("save_treatment", { name, treatment }),
  removeTreatment: (id) => invoke("remove_treatment", { id }),
  readTreatedWaveform: (id, from, to, width) => invoke("read_treated_waveform", { id, from, to, width }),
  findSpeakers: (layer, ask) => invoke("find_speakers", { layer, ask }),
  forgetVoices: (project) => invoke("forget_voices", { project }),
  findText: (where, query) => invoke("find_text", { place: where, query }),
  findFiles: (text) => invoke("find_files", { text }),
  replaceText: (query, text, segments) => invoke("replace_text", { query, with: text, segments }),
  readEdits: (layer) => invoke("read_edits", { layer }),
  readDifferences: (layer, before, after) => invoke("read_differences", { layer, before, after }),
  restoreText: (layer, edit, only) => invoke("restore_text", { layer, edit, only }),
  hearAgain: (layer, ids, options) => invoke("hear_again", { layer, ids, options }),
  alignWords: (layer, ids, options) => invoke("align_words", { layer, ids, options }),
  otherLanguages: (layer) => invoke("other_languages", { layer }),
  batchNames: (batch) => invoke("batch_names", { batch }),
  exportBatch: (batch, title, show) => invoke("export_batch", { batch, title, show }),
  shareSizes: (project) => invoke("share_sizes", { project }),
  shareProject: (project, contents, password, title) => invoke("share_project", { project, contents, password, title }),
  bringProject: (title, originalsTitle, password) => invoke("bring_project", { title, originalsTitle, password }),
  protectProject: (id, password) => invoke("protect_project", { id, password }),
  changePassword: (id, old, password) => invoke("change_password", { id, old, new: password }),
  unprotectProject: (id, password) => invoke("unprotect_project", { id, password }),
  closeProject: (id) => invoke("close_project", { id }),
  openProject: (id, password) => invoke("open_project", { id, password }),
  removeClosed: (id) => invoke("remove_closed", { id }),
  closeProtected: () => invoke("close_protected"),
  readBackups: () => invoke("read_backups"),
  setBackupPlan: (daily, keep) => invoke("set_backup_plan", { daily, keep }),
  chooseBackupFolder: (title) => invoke("choose_backup_folder", { title }),
  backUp: () => invoke("back_up"),
  restoreFromBackup: (name) => invoke("restore_from_backup", { name }),
  makeCaptions: (text, style) => invoke("make_captions", { text, style }),
  captionStates: (media) => invoke("caption_states", { media }),
  readCaptions: (id) => invoke("read_captions", { id }),
  followText: (id, force) => invoke("follow_text", { id, force }),
  keepCaptions: (id) => invoke("keep_captions", { id }),
  setRules: (id, rules, again) => invoke("set_rules", { id, rules, again }),
  fixCaptions: (id, only) => invoke("fix_captions", { id, only }),
  readSolution: (id, cue, fault) => invoke("read_solution", { id, cue, fault }),
  acceptCaption: (id, cue, fault) => invoke("accept_caption", { id, cue, fault }),
  setStyle: (id, style, every) => invoke("set_style", { id, style, every }),
  readStyles: () => invoke("read_styles"),
  saveStyle: (id, name, style) => invoke("save_style", { id, name, style }),
  removeStyle: (id) => invoke("remove_style", { id }),
  readFonts: () => invoke("read_fonts"),
  drawCaption: (id, beside, style, at, width, height) =>
    invoke("draw_caption", { id, beside, style, at: Math.round(at), width, height }),
  drawSample: (text, language, style, at, width, height) =>
    invoke("draw_sample", { text, language, style, at: Math.round(at), width, height }),
  readVideo: (media) => invoke("read_video", { media }),
  chooseVideoFolder: (title) => invoke("choose_video_folder", { title }),
  openVideoFolder: () => invoke("open_video_folder"),
  chooseSound: (media, title) => invoke("choose_sound", { media, title }),
  renderVideo: (ask) => invoke("render_video", { ask }),
  renderSample: (ask, at) => invoke("render_sample", { ask, at: Math.round(at) }),
  sampleAddress: (turn) => `${played()}/sample/${turn}`,
  filmAddress: (media) => `${played()}/film/${media}`,
  playsFilms: () => played() !== "",
  frameAddress: (media, at) => `${films}/frame/${media}/${Math.max(0, Math.round(at))}`,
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
    subscribe<{ media: string; copy: SoundCopy; at: number; playing: boolean }>("cuebrook-sound", (event) =>
      tell({ kind: "sound", ...event.payload }),
    ),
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
  return sampleLibrary(query.has("empty"), query.get("trouble"), query.has("long"));
}

/** What went wrong, whatever the way it arrived. */
export function problemOf(error: unknown): Problem {
  if (typeof error === "object" && error !== null && "code" in error) return error as Problem;
  return { code: "unexpected", detail: String(error) };
}
