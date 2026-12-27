import type {
  Acceleration,
  Folder,
  ImportView,
  Library,
  LibraryEvent,
  LogLine,
  Media,
  Probe,
  Project,
  ProjectView,
  Tag,
  Model,
  Passage,
  Task,
  Provider,
  Vault,
} from "./library.ts";
import {
  sampleClosed,
  sampleDone,
  sampleEmptyProject,
  sampleProject,
  sampleRunning,
  sampleMedia,
} from "./sample-ids.ts";
import { samplePlugins } from "./sample-plugins.ts";
import { sampleTexts } from "./sample-texts.ts";

/** An example library that lives in memory, for the browser and for the checks. It is the one of the approved screens. */
const HOUR = 60 * 60 * 1000;
const MINUTE = 60 * 1000;

const audio = (stream: number, title: string | null = null, channels = 1, sampleRate = 48_000) => ({
  stream,
  codec: "aac",
  sampleRate,
  channels,
  bits: null as number | null,
  bitRate: 192_000,
  language: null,
  title,
});
const probe = (minutes: number, size?: [number, number], tracks = [audio(1)], codec = "h264"): Probe => ({
  container: "",
  duration: minutes * MINUTE,
  audio: tracks,
  video: size ? { codec, width: size[0], height: size[1], frameRate: [25, 1] } : null,
});

export function sampleLibrary(empty: boolean, trouble: string | null = null, long = false): Library {
  const start = Date.now();
  let last = 0;
  const id = () => `00000000-0000-7000-8000-${String((last += 1)).padStart(12, "0")}`;
  const ears = new Set<(event: LibraryEvent) => void>();
  let vaults: Vault[] = empty
    ? []
    : [
        { project: sampleClosed, name: "Fontes protegidas", media: 7, closed: start - 26 * HOUR, size: 48_000_000 },
        { project: sampleProject, name: "Documentário do rio", media: 0, closed: null, size: 0 },
      ];
  const tell = (event: LibraryEvent) => ears.forEach((hear) => hear(event));
  const changed = <T>(value: T): T => {
    queueMicrotask(() => tell({ kind: "library" }));
    return value;
  };

  let folders: Folder[] = [];
  let tags: Tag[] = [];
  let projects: ProjectView[] = [];
  let table: ImportView = { folder: null, busy: false, files: [], ignored: 0, unread: 0, cut: false };
  const missing = () => Promise.reject({ code: "not-found" });
  const find = (key: string) => projects.find((view) => view.project.id === key);
  const media = (key: string) => projects.flatMap((view) => view.media).find((one) => one.id === key);
  const edit = async (key: string, work: (project: Project) => void) => {
    const view = find(key);
    if (!view) return missing();
    work(view.project);
    return changed(undefined);
  };
  const file = (name: string, format: string, details: Probe, more: Partial<Media> = {}): Media => {
    const tracks = details.audio.map((track) => ({ ...track, id: id() }));
    return {
      id: id(),
      name,
      path: `/Volumes/Edicao/Rio/${name}.${format}`,
      size: (details.duration ?? 0) * 700,
      format,
      probe: details,
      chosen: tracks[0]?.id ?? null,
      preparation: "done",
      tracks,
      source: "here",
      ...more,
    };
  };

  if (!empty) {
    const folder = (name: string, parent: string | null = null) => {
      const one = { id: id(), parent, name };
      folders.push(one);
      return one.id;
    };
    const tag = (name: string, color: Tag["color"]) => {
      const one = { id: id(), name, color };
      tags.push(one);
      return one.id;
    };
    const work = folder("Produção 2026");
    folder("Entrevistas", work);
    folder("Trailers", work);
    const clients = folder("Clientes");
    folder("Pessoal");
    const [politics, urgent, nature, lesson] = [
      tag("geopolítica", "blue"),
      tag("urgente", "red"),
      tag("ambiente", "green"),
      tag("aula", "purple"),
    ];
    const river = [
      file(
        "Entrevista 04, Tomás Reis",
        "mp4",
        probe(72, [3840, 2160], [audio(1, "Microfone de lapela"), audio(2, null, 2)]),
        { id: sampleMedia },
      ),
      file("Imagens da ponte, dia 2", "mov", probe(24, [1920, 1080], [])),
      file("Arquivo da ponte, 1987", "avi", probe(8, [720, 480])),
      file("Entrevista 03, Lúcia Prado", "mkv", probe(56, [1920, 1080])),
      file("Narração, bloco A", "wav", probe(18, undefined, [{ ...audio(0), bits: 24 }])),
      file("Discurso na câmara", "mkv", probe(108, [1280, 720]), { preparation: "waiting" }),
      file("Reunião de pauta", "m4a", probe(42), { source: "missing" }),
      file("Entrevista 02, Lúcia Prado", "mp4", probe(48, [1920, 1080]), { source: "changed" }),
      file("Rádio comunitária", "wma", probe(28, undefined, [audio(0, null, 1, 44_100)]), { preparation: "failed" }),
    ];
    const project = (
      name: string,
      days: number,
      tagIds: string[],
      more: Partial<Project> = {},
      files: Media[] = [],
    ) => {
      const at = start - days * 24 * HOUR;
      projects.push({
        project: {
          id: id(),
          folder: work,
          name,
          description: "",
          language: null,
          favorite: false,
          shelf: { shelf: "active" },
          created: at - 40 * 24 * HOUR,
          changed: at,
          tags: tagIds,
          ...more,
        },
        media: files,
        originals: files.reduce((sum, one) => sum + one.size, 0),
        working: files.length * 9_000_000,
      });
    };
    const talks = (count: number) =>
      Array.from({ length: count }, (_, index) => file(`Gravação ${index + 1}`, "mp3", probe(31 + index * 7)));
    const about = "Longa sobre o fechamento da ponte e a represa.";
    project(
      "Documentário do rio",
      0,
      [nature, urgent],
      { id: sampleProject, favorite: true, language: "en", description: about },
      river,
    );
    project("Debate na câmara", 1, [politics], {}, talks(3));
    project("Série Vozes do porto", 3, [nature], { favorite: true }, talks(8));
    project("Aulas de história oral", 6, [lesson], { folder: null }, talks(5));
    project("Pronunciamentos de dezembro", 9, [politics], { favorite: true, folder: clients }, talks(6));
    project("Podcast Margem", 12, [lesson], { folder: clients }, talks(4));
    project("Projeto novo", 13, [], { id: sampleEmptyProject, folder: null });
    project("Reuniões de equipe", 40, [lesson], { shelf: { shelf: "archived" } }, talks(2));
    project("Teste de câmera", 60, [], { shelf: { shelf: "bin", since: start - 12 * 24 * HOUR } }, talks(1));
    const found = (size: number, details: Probe, check: "ready" | "choose-track" | "picture-only" = "ready") => ({
      size,
      probe: details,
      check,
      damage: null,
    });
    const lapel = [audio(1, "Microfone de lapela"), audio(2, "Som ambiente da câmera", 2)];
    const nothing = probe(0, undefined, []);
    table = {
      folder: "Dia 3",
      busy: false,
      ignored: 2,
      unread: 0,
      cut: false,
      files: [
        ["Entrevista 04, Tomás Reis.mp4", "mp4", found(41e9, probe(72, [3840, 2160], lapel), "choose-track")],
        ["Imagens drone.ts", "ts", found(18e9, probe(36, [3840, 2160], [], "hevc"), "picture-only")],
        ["Gravador de mão 0012.wav", "wav", found(2.1e9, probe(125, undefined, [{ ...audio(0, null, 2), bits: 24 }]))],
        ["Rádio comunitária.wma", "wma", found(27e6, probe(28, undefined, [audio(0, null, 1, 44_100)]))],
        [
          "Depoimento_final.mov",
          "mov",
          { size: 3e9, probe: { ...nothing, duration: null }, check: "damaged", damage: "ends-early" },
        ],
        ["Compra digital.m4v", "m4v", { size: 4e9, probe: probe(98, [1920, 1080]), check: "protected", damage: null }],
      ].map(([name, format, result]) => ({
        name: name as string,
        format: format as string,
        folder: "Dia 3",
        found: result as ImportView["files"][number]["found"],
        problem: null,
      })),
    };
  }

  const model = (id: string, name: string, gb: number, accuracy: number, more: Partial<Model> = {}): Model => ({
    id,
    name,
    size: gb * 1e9,
    memory: gb * 1.3e9 + 3e8,
    accuracy,
    languages: null,
    licence: "MIT",
    version: "2024-10-29",
    url: "https://huggingface.co/ggerganov/whisper.cpp",
    state: "absent",
    kind: "speech",
    family: "",
    arriving: null,
    problem: null,
    fits: true,
    ...more,
  });
  let models: Model[] = [
    model("whisper-tiny", "Whisper tiny", 0.078, 1),
    model("whisper-base", "Whisper base", 0.148, 2, empty ? {} : { state: "installed" }),
    model("whisper-small", "Whisper small", 0.488, 3, empty ? {} : { state: "changed" }),
    model("whisper-medium", "Whisper medium", 1.53, 4, empty ? {} : { state: "partial", bytes: 1.09e9 }),
    model(
      "whisper-large-v3-turbo-q5",
      "Whisper large-v3-turbo, compact",
      0.574,
      5,
      empty ? {} : { state: "installed" },
    ),
    model("whisper-large-v3-turbo", "Whisper large-v3-turbo", 1.62, 5, empty ? {} : { arriving: 0.75e9 }),
    model("distil-large-v3.5", "Distil-Whisper large-v3.5", 1.52, 5, { languages: ["en"] }),
    model("whisper-large-v3", "Whisper large-v3", 3.1, 6, { fits: false }),
    model("hy-mt3-1.8b", "Hy-MT3 1.8B", 1.35, 4, {
      kind: "translation",
      licence: "Apache-2.0",
      ...(empty ? {} : { state: "installed" as const }),
    }),
    model("hy-mt3-7b", "Hy-MT3 7B", 5.15, 6, { kind: "translation", licence: "Apache-2.0" }),
    model("madlad400-3b", "MADLAD-400 3B", 1.86, 2, { kind: "translation", licence: "Apache-2.0" }),
    model("gemma-4-e4b", "Gemma 4 E4B", 4.59, 5, {
      kind: "language",
      state: empty ? "absent" : "installed",
      licence: "Apache-2.0",
    }),
    model("titanet-small", "TitaNet small", 0.04, 4, {
      kind: "voices",
      licence: "Apache-2.0",
      ...(empty ? {} : { state: "installed" as const }),
    }),
    model("spleeter-2", "Spleeter, two stems", 0.039, 3, { kind: "sound" }),
    model("supertonic-3", "Supertonic 3", 0.401, 5, { kind: "speaking", licence: "OpenRAIL-M" }),
    model("embeddinggemma-2", "EmbeddingGemma 2", 0.31, 4, {
      kind: "meaning",
      state: empty ? "absent" : "installed",
      licence: "Apache-2.0",
    }),
  ];
  const provider = (id: string, name: string, model: string, price: number | null, more: Partial<Provider> = {}) => ({
    id,
    name,
    hasKey: false,
    model,
    textModel: id === "openai" ? "gpt-6.1-terra" : "",
    transcribes: id !== "deepl",
    translates: id !== "deepgram" && id !== "assemblyai",
    writes: id === "openai" || id === "compatible",
    textPrice: { openai: 3e6, google: 20e6, deepl: 25e6 }[id] ?? null,
    address: "",
    limit: 10e6,
    price,
    spent: 0,
    wordTimes: id !== "openai",
    findsLanguage: id !== "google",
    ...more,
  });
  const measure = (model: string, took: number, errors: number, card: boolean) => ({
    model,
    at: start - 2 * HOUR,
    took,
    sound: 11_000,
    errors,
    card,
  });
  let acceleration: Acceleration = {
    measures: empty
      ? []
      : [measure("whisper-large-v3-turbo-q5", 900, 0, true), measure("whisper-base", 560, 1 / 22, false)],
    allowed: true,
    cores: null,
    automaticCores: 6,
    mostCores: 12,
    tasks: 1,
    mostTasks: 4,
    device: empty ? null : { name: "Apple M3 Pro", memory: 24 * 2 ** 30 },
    proofs: empty
      ? []
      : [
          {
            device: "Apple M3 Pro",
            model: "whisper-large-v3-turbo-q5",
            right: true,
            fell: start - 3 * HOUR,
            card: 900,
            processor: 4200,
          },
          { device: "Apple M3 Pro", model: "whisper-tiny", right: true, fell: null, card: 420, processor: 310 },
          { device: "Apple M3 Pro", model: "whisper-base", right: false, fell: null, card: 510, processor: 560 },
        ],
  };
  let providers: Provider[] = [
    provider("openai", "OpenAI", "gpt-transcribe", 4500, empty ? {} : { hasKey: true, spent: 3.42e6 }),
    provider("deepgram", "Deepgram", "nova-3", 5200, empty ? {} : { hasKey: true, spent: 0.86e6, limit: 5e6 }),
    provider("assemblyai", "AssemblyAI", "assemblyai-stt-3-7", 3500),
    provider("google", "Google", "latest_long", 24_000),
    provider("deepl", "DeepL", "", null, empty ? {} : { hasKey: true, spent: 4.6e6, limit: 5e6 }),
    provider("compatible", "", "whisper-1", null),
  ];
  const setProvider = async (key: string, part: Partial<Provider>) => {
    providers = providers.map((one) => (one.id === key ? { ...one, ...part } : one));
  };
  let offline = false;
  const setModel = async (key: string, part: Partial<Model>) => {
    models = models.map((one) => (one.id === key ? { ...one, ...part } : one));
    tell({ kind: "models" });
  };
  const passage = (from: number, text: string, doubt: Passage["doubt"] = null): Passage => ({
    from,
    to: from + 4000,
    text,
    words: [],
    doubt,
  });
  const passages = [
    passage(12_000, " The gates were opened twice that week."),
    passage(17_000, " Twice, and nobody told the town."),
    passage(21_000, " We heard the water before we heard the news.", "low-confidence"),
    passage(28_000, " Thank you. Thank you. Thank you. Thank you.", "repeated"),
    passage(39_000, " My father moved the boats at four in the morning."),
    passage(45_000, " By six the lower street was gone."),
  ];
  let tasks: Task[] = [];
  if (!empty) {
    const river = find(sampleProject)!;
    const task = (key: string, index: number, state: Task["state"], share: number, more: Partial<Task> = {}): Task => {
      const { id: mediaId, name, probe: details } = river.media[index];
      const duration = details.duration ?? 0;
      return {
        id: key,
        media: mediaId,
        kind: "transcribe",
        layer: null,
        follows: null,
        spent: 0,
        state,
        priority: 0,
        tries: 0,
        problem: null,
        interrupted: false,
        hidden: false,
        forgotten: false,
        created: start - 3 * HOUR,
        started: state === "waiting" ? null : start - 1.2 * HOUR,
        finished: state === "done" || state === "failed" ? start - HOUR : null,
        saved: duration * share,
        name,
        project: river.project.id,
        projectName: river.project.name,
        duration,
        model: "whisper-large-v3-turbo-q5",
        service: null,
        language: "en",
        ...more,
      };
    };
    tasks = [
      task(sampleRunning, 0, "running", 0.64),
      task(id(), 5, "waiting", 0.38, { interrupted: true }),
      task(id(), 3, "waiting", 0),
      task(id(), 4, "paused", 0.2),
      task(id(), 8, "failed", 0.1, { problem: "out-of-memory", tries: 2 }),
      task(sampleDone, 2, "done", 1),
    ];
  }
  const moveTask = async (key: string, part: Partial<Task>) => {
    tasks = tasks.map((one) => (one.id === key ? { ...one, ...part } : one));
    tell({ kind: "tasks" });
  };

  const wave = (width: number): [number, number][] =>
    Array.from({ length: width }, (_, index) => {
      const size = Math.round((0.25 + 0.75 * Math.abs(Math.sin(index / 9))) * (40 + ((index * 37) % 60)));
      return [-size, size];
    });

  const texts = sampleTexts({ long, empty, start, id, tell, changed, find, media });

  return {
    state: async () => ({ problem: trouble ? { code: trouble } : null, hasTools: !empty, backups: 1 }),
    restoreBackup: async () => {},
    read: async () => ({
      projects: projects
        .map((view) => ({
          ...view.project,
          media: view.media.length,
          duration: view.media.reduce((sum, one) => sum + (one.probe.duration ?? 0), 0),
        }))
        .sort((a, b) => b.changed - a.changed),
      folders: [...folders],
      tags: [...tags],
      vaults,
    }),
    async createProject(name, folder) {
      const now = Date.now();
      const project: Project = {
        id: id(),
        folder,
        name,
        description: "",
        language: null,
        favorite: false,
        shelf: { shelf: "active" },
        created: now,
        changed: now,
        tags: [],
      };
      projects.push({ project, media: [], originals: 0, working: 0 });
      return changed(project.id);
    },
    editProject: (key, next) => edit(key, (project) => Object.assign(project, next, { changed: Date.now() })),
    async duplicateProject(key, name) {
      const view = find(key);
      if (!view) return missing();
      const copy = structuredClone(view);
      Object.assign(copy.project, { id: id(), name, favorite: false, shelf: { shelf: "active" }, changed: Date.now() });
      copy.media.forEach((one) => (one.id = id()));
      projects.push(copy);
      return changed(copy.project.id);
    },
    moveProject: (key, folder) => edit(key, (project) => (project.folder = folder)),
    markFavorite: (key, favorite) => edit(key, (project) => (project.favorite = favorite)),
    archiveProject: (key, on) => edit(key, (project) => (project.shelf = { shelf: on ? "archived" : "active" })),
    binProject: (key) => edit(key, (project) => (project.shelf = { shelf: "bin", since: Date.now() })),
    unbinProject: (key) => edit(key, (project) => (project.shelf = { shelf: "active" })),
    async removeProject(key) {
      projects = projects.filter((view) => view.project.id !== key);
      return changed(undefined);
    },
    async createFolder(name, parent) {
      const one = { id: id(), parent, name };
      folders = [...folders, one];
      return changed(one.id);
    },
    async renameFolder(key, name) {
      folders = folders.map((one) => (one.id === key ? { ...one, name } : one));
      return changed(undefined);
    },
    async moveFolder(key, to) {
      folders = folders.map((one) => (one.id === key ? { ...one, parent: to } : one));
      return changed(undefined);
    },
    async removeFolder(key) {
      const above = folders.find((one) => one.id === key)?.parent ?? null;
      folders = folders
        .filter((one) => one.id !== key)
        .map((one) => (one.parent === key ? { ...one, parent: above } : one));
      projects.forEach((view) => view.project.folder === key && (view.project.folder = above));
      return changed(undefined);
    },
    async createTag(name, color) {
      const old = tags.find((one) => one.name.toLowerCase() === name.toLowerCase());
      if (old) return old.id;
      const one = { id: id(), name, color };
      tags = [...tags, one];
      return changed(one.id);
    },
    async removeTag(key) {
      tags = tags.filter((one) => one.id !== key);
      projects.forEach((view) => (view.project.tags = view.project.tags.filter((one) => one !== key)));
      return changed(undefined);
    },
    readProject: async (key) => structuredClone(find(key) ?? (await missing())),
    chooseMedia: async () => {
      tell({ kind: "import" });
      return table.files.length > 0;
    },
    readImport: async () => structuredClone(table),
    async cancelImport() {
      table = { ...table, folder: null, files: [], ignored: 0 };
      tell({ kind: "import" });
    },
    async acceptImport(key, picks) {
      const view = find(key);
      if (!view) return missing();
      const added = picks.map(({ file: index }) => {
        const one = table.files[index];
        return file(one.name.replace(/\.\w+$/, ""), one.format, one.found!.probe);
      });
      view.media.push(...added);
      table = { ...table, files: [] };
      return changed(added.map((one) => one.id));
    },
    async readMedia(key) {
      const view = projects.find((one) => one.media.some((item) => item.id === key));
      return view ? { ...media(key)!, project: view.project.id } : missing();
    },
    async removeMedia(key) {
      projects.forEach((view) => (view.media = view.media.filter((one) => one.id !== key)));
      return changed(undefined);
    },
    async chooseTrack(key, track) {
      const one = media(key);
      if (one) one.chosen = track;
      return changed(undefined);
    },
    async prepareAgain(key) {
      const one = media(key);
      if (one) one.preparation = "done";
      return changed(undefined);
    },
    async findMedia(key) {
      const one = media(key);
      if (one) one.source = "here";
      return changed(true);
    },
    readWaveform: async (key, _from, _to, width) => (media(key)?.preparation === "done" ? wave(width) : null),
    readPicture: async () => null,
    readCover: async () => null,
    readHealth: async () => ({
      version: "1.0.0",
      system: "macos",
      processor: "x86_64",
      libraryVersion: 1,
      hasTools: true,
      projects: projects.length,
      media: projects.reduce((sum, view) => sum + view.media.length, 0),
      database: 1_300_000,
      working: 312_000_000,
      models: empty ? 0 : 1_810_000_000,
      temporary: 0,
      backups: 0,
      logs: 48_000,
      home: "/Users/helena/Library/Application Support/Cuebrook",
      folders: empty ? [] : ["/Volumes/Edicao/Rio", "/Volumes/Arquivo/Rio"],
    }),
    readLog: async (): Promise<LogLine[]> => [
      { at: start - 5 * MINUTE, level: "info", module: "media", note: "prepared", seconds: 4320, took: 41 },
      { at: start - 6 * MINUTE, level: "warning", module: "media", note: "not-prepared", code: "file-missing" },
      { at: start - 7 * MINUTE, level: "info", module: "import", note: "imported", files: 4 },
      { at: start - 9 * MINUTE, level: "warning", module: "app", note: "closed-by-force" },
      { at: start - 9 * MINUTE, level: "info", module: "app", note: "opened", version: "1.0.0" },
    ],
    checkLibrary: async () => 0,
    readReport: async () => "Cuebrook 1.0.0\nmacos x86_64\n",
    saveReport: async () => true,
    openFolder: async () => {},
    measureModel: async (key) => {
      const result = measure(key, 700, 0, false);
      const others = acceleration.measures.filter((one) => one.model !== key);
      acceleration = { ...acceleration, measures: [...others, result] };
      return result;
    },
    trySample: async () => ({
      text: "And so, my fellow Americans, ask not what your country can do for you, ask what you can do for your country.",
      sound: 11_000,
      took: 1_400,
      right: true,
    }),
    readModels: async () => ({
      models,
      own: empty ? [] : [{ file: "rádio AM.bin", size: 1.6e9 }],
      folder: "/Users/helena/Library/Application Support/Cuebrook/models",
      free: 212e9,
      hardware: { processor: "Apple M3 Pro", cores: 12, memory: 36e9, freeMemory: 24e9, busy: 34 },
      suggested: "whisper-large-v3-turbo-q5",
      suggestedTranslator: "hy-mt3-1.8b",
      offline,
    }),
    downloadModel: (key) => setModel(key, { arriving: 0, problem: null }),
    stopDownload: (key) => setModel(key, { arriving: null, state: "partial", bytes: 5e7 }),
    removeModel: (key) => setModel(key, { arriving: null, state: "absent" }),
    verifyModel: async () => true,
    importModel: async () => true,
    findModels: async (title) =>
      empty || title ? null : { folder: "/Volumes/Cuebrook/cuebrook-models", models: ["whisper-medium"], size: 1.5e9 },
    bringModels: async () => [],
    async setOffline(on) {
      offline = on;
      tell({ kind: "models" });
    },
    readHardware: async () => ({
      processor: "Apple M3 Pro",
      cores: 12,
      memory: 36e9,
      freeMemory: 20.7e9,
      busy: 34,
    }),
    readAcceleration: async () => acceleration,
    setTasks: async (count) => {
      acceleration = { ...acceleration, tasks: count };
    },
    setAcceleration: async (allowed, cores) => {
      acceleration = { ...acceleration, allowed, cores };
    },
    forgetProofs: async () => {
      acceleration = { ...acceleration, proofs: [] };
    },
    async protectProject(key) {
      const one = projects.find((view) => view.project.id === key)!;
      vaults = [...vaults, { project: key, name: one.project.name, media: 0, closed: null, size: 0 }];
      tell({ kind: "library" });
    },
    changePassword: async () => {},
    async unprotectProject(key) {
      vaults = vaults.filter((one) => one.project !== key);
      tell({ kind: "library" });
    },
    async closeProject(key) {
      vaults = vaults.map((one) => (one.project === key ? { ...one, closed: Date.now(), size: 2e6 } : one));
      tell({ kind: "library" });
    },
    async openProject() {
      return Promise.reject({ code: "wrong-password" });
    },
    async removeClosed(key) {
      vaults = vaults.filter((one) => one.project !== key);
      tell({ kind: "library" });
    },
    closeProtected: async () => 0,
    readProviders: async () => providers,
    saveKey: (key) => setProvider(key, { hasKey: true }),
    removeKey: (key) => setProvider(key, { hasKey: false }),
    setProvider: (key, model, textModel, address, limit) => setProvider(key, { model, textModel, address, limit }),
    testProvider: async () => 400,
    readConnections: async () =>
      empty
        ? []
        : [
            { at: start - 4 * MINUTE, host: "api.openai.com", purpose: "audio", sent: 14_000_000 },
            { at: start - HOUR, host: "huggingface.co", purpose: "model", sent: 0 },
          ],
    readTasks: async () => structuredClone(tasks),
    async transcribe(keys, options) {
      const added = keys.map((key): Task => {
        const view = projects.find((one) => one.media.some((item) => item.id === key))!;
        const one = media(key)!;
        return {
          id: id(),
          media: key,
          kind: "transcribe",
          layer: null,
          follows: null,
          spent: 0,
          state: "waiting",
          priority: 0,
          tries: 0,
          problem: null,
          interrupted: false,
          hidden: false,
          forgotten: false,
          created: Date.now(),
          started: null,
          finished: null,
          saved: 0,
          name: one.name,
          project: view.project.id,
          projectName: view.project.name,
          duration: one.probe.duration ?? 0,
          model: options.model,
          service: options.service,
          language: options.language,
        };
      });
      tasks = [...tasks, ...added];
      tell({ kind: "tasks" });
      return added.map((one) => one.id);
    },
    pauseTask: (key) => moveTask(key, { state: "paused" }),
    resumeTask: (key) => moveTask(key, { state: "waiting" }),
    cancelTask: (key) => moveTask(key, { state: "cancelled", finished: Date.now() }),
    retryTask: (key) => moveTask(key, { state: "waiting", problem: null }),
    prioritizeTask: (key, priority) => moveTask(key, { priority }),
    async forgetFinished() {
      tasks = tasks.filter((one) => !["done", "failed", "cancelled"].includes(one.state));
      tell({ kind: "tasks" });
    },
    saveTable: async () => true,
    notify: async () => {},
    keepAwake: async () => {},
    async hideFinished() {
      tasks = tasks.map((one) => (one.finished ? { ...one, hidden: true } : one));
      tell({ kind: "tasks" });
    },
    async readTranscript(key) {
      const task = tasks.find((one) => one.id === key);
      if (!task) return missing();
      // In a task that runs, the newest are the last ones that were saved.
      const shift = task.state === "running" ? Math.floor(task.saved / 1000) * 1000 - 50_000 : 0;
      const moved = passages.map((one) => ({ ...one, from: one.from + shift, to: one.to + shift }));
      return { task, passages: task.saved ? moved : [] };
    },
    ...texts,
    ...samplePlugins(empty, start, tell),
    listen(hear) {
      ears.add(hear);
      return () => ears.delete(hear);
    },
  };
}
