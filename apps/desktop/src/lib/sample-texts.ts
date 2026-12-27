import type {
  Backups,
  Batch,
  Change,
  Edit,
  Match,
  Query,
  Speaker,
  Where,
  Choices,
  Glossary,
  Layer,
  LayerView,
  Library,
  LibraryEvent,
  Media,
  OpenedSubtitles,
  ProjectView,
  Segment,
  Term,
  TextLine,
} from "./library.ts";
import { sampleMedia, sampleProject, sampleText } from "./sample-ids.ts";

const HOUR = 3_600_000;
const said: [string, Record<string, string>][] = [
  [
    "When did you first notice the water rising?",
    {
      "pt-BR": "Quando você percebeu que a água estava subindo?",
      es: "¿Cuándo notó por primera vez que el agua subía?",
      de: "Wann haben Sie zum ersten Mal bemerkt, dass das Wasser steigt?",
      ar: "متى لاحظت لأول مرة أن الماء يرتفع؟",
    },
  ],
  [
    "The spring before the bridge closed.",
    {
      "pt-BR": "Na primavera antes de fecharem a ponte.",
      es: "La primavera antes de que cerraran el puente.",
      de: "Im Frühling, bevor die Brücke geschlossen wurde.",
      ar: "في الربيع قبل إغلاق الجسر.",
    },
  ],
  [
    "The river does not wait for the city to decide.",
    {
      "pt-BR": "O rio não espera a cidade decidir.",
      es: "El río no espera a que la ciudad decida.",
      de: "Der Fluss wartet nicht, bis die Stadt entscheidet.",
      ar: "النهر لا ينتظر قرار المدينة.",
    },
  ],
  [
    "And who was making the decisions?",
    {
      "pt-BR": "E quem tomava as decisões?",
      es: "¿Y quién tomaba las decisiones?",
      de: "Und wer hat die Entscheidungen getroffen?",
      ar: "ومن كان يتخذ القرارات؟",
    },
  ],
  [
    "Nobody wanted to sign their name. The floodgate was opened twice.",
    {
      "pt-BR": "Ninguém queria assinar embaixo. A represa foi aberta duas vezes.",
      es: "Nadie quería firmar con su nombre. La compuerta se abrió dos veces.",
      de: "Niemand wollte mit seinem Namen unterschreiben. Das Schleusentor wurde zweimal geöffnet.",
      ar: "لم يرغب أحد في التوقيع باسمه. فُتحت البوابة مرتين.",
    },
  ],
  [
    "So the water decided.",
    {
      "pt-BR": "Então a água decidiu.",
      es: "Así que decidió el agua.",
      de: "Also entschied das Wasser.",
      ar: "فقرر الماء.",
    },
  ],
  [
    "The water, and three men in a room with no windows.",
    {
      "pt-BR": "A água e três homens em uma sala sem janelas.",
      es: "El agua y tres hombres en una sala sin ventanas.",
      de: "Das Wasser und drei Männer in einem Raum ohne Fenster.",
      ar: "الماء وثلاثة رجال في غرفة بلا نوافذ.",
    },
  ],
  [
    "I have their names. I have had them since eighty-seven.",
    {
      "pt-BR": "Tenho os nomes deles. Tenho desde oitenta e sete.",
      es: "Tengo sus nombres. Los tengo desde el ochenta y siete.",
      de: "Ich habe ihre Namen. Ich habe sie seit siebenundachtzig.",
      ar: "لدي أسماؤهم منذ عام سبعة وثمانين.",
    },
  ],
  [
    "Would you say them now?",
    {
      "pt-BR": "Você diria esses nomes agora?",
      es: "¿Los diría ahora?",
      de: "Würden Sie sie jetzt nennen?",
      ar: "هل تذكرهم الآن؟",
    },
  ],
  [
    "No. Not on camera. Not while my sister lives there.",
    {
      "pt-BR": "Não. Não diante da câmera. Não enquanto minha irmã morar lá.",
      es: "No. No ante la cámara. No mientras mi hermana viva allí.",
      de: "Nein. Nicht vor der Kamera. Nicht, solange meine Schwester dort wohnt.",
      ar: "لا. ليس أمام الكاميرا. ليس وأختي تعيش هناك.",
    },
  ],
];

interface Place {
  empty: boolean;
  /** Four hours of speech, for the checks of speed. */ long: boolean;
  start: number;
  id: () => string;
  tell: (event: LibraryEvent) => void;
  changed: <T>(value: T) => T;
  find: (key: string) => ProjectView | undefined;
  media: (key: string) => Media | undefined;
}

/** Texts, translations and glossaries that live only in the page, for who builds the interface and for the checks. */
export function sampleTexts({ empty, long, start, id, tell, changed, find, media }: Place) {
  const segment = (from: number, to: number, text: string, more: Partial<Segment> = {}): Segment => ({
    id: id(),
    from,
    to,
    text,
    words: [],
    source: null,
    sourceText: null,
    speaker: null,
    reviewed: false,
    locked: false,
    favorite: false,
    note: "",
    origin: "machine",
    ...more,
  });
  const words = (from: number, to: number, text: string, weak = -1) => {
    const list = text.split(" ");
    const step = (to - from) / list.length;
    return list.map((word, at) => ({
      text: ` ${word}`,
      from: Math.round(from + at * step),
      to: Math.round(from + (at + 1) * step),
      confidence: at === weak ? 0.42 : 0.96,
    }));
  };
  let layers: (Layer & { state: LayerView["state"] })[] = [];
  const texts = new Map<string, Segment[]>();
  const undone = new Map<string, { back: Segment[][]; forth: Segment[][] }>();
  const layer = (key: string, kind: Layer["kind"], language: string, more: Partial<LayerView> = {}) => {
    layers.push({
      id: key,
      media: sampleMedia,
      kind,
      language,
      source: kind === "translation" ? sampleText : null,
      name: "",
      engine: kind === "translation" ? "hy-mt3-1.8b" : "whisper-large-v3-turbo-q5",
      chosen: true,
      created: start - 2 * HOUR,
      state: "done",
      ...more,
    });
    return key;
  };
  let speakers: Speaker[] = empty
    ? []
    : [
        { id: id(), name: "Marina Duarte", role: "interviewer", tone: 1 },
        { id: id(), name: "Tomás Reis", role: "interviewee", tone: 2 },
      ];
  const history = new Map<string, Edit[]>();
  if (!empty) {
    let at = 864_000;
    const passages = long ? Array.from({ length: 4_200 }, (_, at) => said[at % said.length]) : said;
    if (long) at = 0;
    const original = passages.map(([text], index) => {
      const from = at;
      at += 2_400 + text.length * 45;
      return segment(from, at - 200, text, {
        words: words(from, at - 200, text, index === 6 ? 4 : -1),
        reviewed: index < 5,
        locked: index < 2,
        speaker: speakers[[0, 3, 5, 8].includes(index) ? 0 : 1].id,
        favorite: index === 2,
        note: index === 7 ? "Conferir a lista com a Lúcia." : "",
      });
    });
    texts.set(layer(sampleText, "transcript", "en"), original);
    const translate = (language: string, done: number, reviewed: number) =>
      original.slice(0, done).map((one, index) =>
        segment(one.from, one.to, said[index][1][language] ?? said[index][1].es, {
          source: one.id,
          sourceText: index === 4 ? "Nobody wanted to sign their name. The dam was opened twice." : one.text,
          reviewed: index < reviewed,
          locked: index < reviewed && index !== 2,
        }),
      );
    texts.set(
      layer(id(), "translation", "pt-BR", { chosen: false, engine: "deepl", name: "" }),
      translate("pt-BR", 10, 0),
    );
    texts.set(layer(id(), "translation", "pt-BR"), translate("pt-BR", 10, 6));
    texts.set(layer(id(), "translation", "es"), translate("es", 10, 4));
    texts.set(layer(id(), "translation", "de"), translate("de", 10, 1));
    texts.set(layer(id(), "translation", "ar", { state: "running" }), translate("ar", 6, 0));
    texts.set(layer(id(), "translation", "zh-Hans", { state: "waiting" }), []);
  }
  const term = (text: string, rule: Term["rule"], translations: Record<string, string> = {}, wrong: string[] = []) => ({
    id: id(),
    text,
    rule,
    translations,
    wrong,
    note: "",
  });
  let glossaries: Glossary[] = empty
    ? []
    : [
        {
          id: id(),
          name: "Rio e represa",
          projects: [sampleProject],
          terms: [
            term("floodgate", "translate", { "pt-BR": "comporta", es: "compuerta", de: "Schleusentor" }),
            term("dam", "translate", { "pt-BR": "represa", es: "presa" }),
            term("Ponte Velha", "keep"),
            term("Tomás Reis", "prefer", {}, ["Tomas Reyes", "Thomas Reis"]),
          ],
        },
        {
          id: id(),
          name: "Geopolítica geral",
          projects: [],
          terms: [
            term("NATO", "translate", { "pt-BR": "OTAN", es: "OTAN" }),
            term("UN Security Council", "translate", { "pt-BR": "Conselho de Segurança da ONU" }),
            term("Kyiv", "prefer", {}, ["Kiev"]),
          ],
        },
      ];
  const choices = new Map<string, Choices>();
  if (!empty) choices.set(sampleProject, { notes: "Pedir à Lúcia a lista dos moradores de 1987." });
  let last: { media: string; at: number } | null = null;
  let playing: ReturnType<typeof setInterval> | undefined;
  let backups: Backups = {
    plan: { folder: empty ? null : "/Volumes/Backup/Cuebrook", daily: !empty, keep: 14 },
    list: empty
      ? []
      : [24, 23, 22].map((day) => ({
          name: `Cuebrook 2026-12-${day} 20.00.04.cuebackup`,
          at: new Date(2026, 11, day, 20).getTime(),
          size: 18_400_000 - (24 - day) * 210_000,
        })),
  };
  /** The same choices of the core, without the forms that are nearly the same. */
  const cut = (text: string, query: Query) => {
    const wanted = query.text.trim();
    if (!wanted) return null;
    const safe = wanted.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const edge = query.whole ? "(?![\\p{L}\\p{N}])" : "";
    const finder = new RegExp(`(${query.whole ? "(?<![\\p{L}\\p{N}])" : ""}${safe}${edge})`, query.case ? "gu" : "giu");
    const pieces = text.split(finder).map((piece, at) => ({ text: piece, hit: at % 2 === 1 }));
    return pieces.length > 1 ? pieces.filter((piece) => piece.text) : null;
  };
  let opened: OpenedSubtitles | null = empty
    ? null
    : {
        name: "Trailer_en.srt",
        format: "srt",
        encoding: "UTF-8",
        language: "en",
        skipped: 1,
        cues: [
          { from: 1_200, to: 3_480, text: "Every river keeps a record." },
          { from: 3_900, to: 6_120, text: "This one kept a bridge." },
          { from: 6_160, to: 6_700, text: "Then came the dam." },
          { from: 8_240, to: 11_000, text: "“Nobody wanted to sign their name.”" },
          { from: 11_480, to: 14_020, text: "What the water decided, the city had to follow." },
        ],
      };
  const missing = () => Promise.reject({ code: "not-found" });
  const set = (key: string, next: Segment[]) => {
    texts.set(
      key,
      [...next].sort((a, b) => a.from - b.from),
    );
    tell({ kind: "text", layer: key });
  };
  const apply = (list: Segment[], change: Change, source: Segment[]): Segment[] => {
    const each = (ids: string[], work: (one: Segment) => Partial<Segment>) =>
      list.map((one) => (ids.includes(one.id) ? { ...one, ...work(one) } : one));
    switch (change.what) {
      case "write":
        return each([change.id], () => ({ text: change.text.trim(), words: [], origin: "person" }));
      case "write-all":
        return change.texts.reduce(
          (all, [key, text]) => all.map((one) => (one.id === key ? { ...one, text, words: [] } : one)),
          list,
        );
      case "mark": {
        const { reviewed, locked, favorite } = change;
        return each(change.ids, (one) => ({
          reviewed: reviewed ?? one.reviewed,
          locked: locked ?? one.locked,
          favorite: favorite ?? one.favorite,
        }));
      }
      case "note":
        return each([change.id], () => ({ note: change.note }));
      case "speaker":
        return each(change.ids, () => ({ speaker: change.speaker }));
      case "time":
        return each([change.id], () => ({ from: change.from, to: change.to }));
      case "keep":
        return each(change.ids, (one) => ({
          sourceText: source.find((other) => other.id === one.source)?.text ?? null,
        }));
      case "remove":
        return list.filter((one) => !change.ids.includes(one.id));
      case "insert":
        return [...list, segment(change.from, change.to, change.text, { origin: "person" })];
      case "split":
        return list.flatMap((one) => {
          if (one.id !== change.id) return [one];
          const middle = one.from + Math.round(((one.to - one.from) * change.at) / one.text.length);
          return [
            { ...one, to: middle, text: one.text.slice(0, change.at).trim(), words: [] },
            { ...one, id: id(), from: middle, text: one.text.slice(change.at).trim(), words: [] },
          ];
        });
      case "join": {
        const joined = list.filter((one) => change.ids.includes(one.id));
        const [first] = joined;
        const whole = {
          ...first,
          to: joined.at(-1)!.to,
          text: joined.map((one) => one.text).join(" "),
          words: joined.flatMap((one) => one.words),
        };
        return [whole, ...list.filter((one) => !change.ids.includes(one.id))];
      }
    }
  };
  const book = (key: string) => {
    if (!undone.has(key)) undone.set(key, { back: [], forth: [] });
    return undone.get(key)!;
  };
  const linesOf = (one: Layer): TextLine[] => {
    const mine = texts.get(one.id) ?? [];
    if (!one.source) return mine.map((item) => ({ source: null, segment: item, outdated: false, terms: [] }));
    return (texts.get(one.source) ?? []).map((source) => {
      const found = mine.find((item) => item.source === source.id) ?? null;
      const terms = glossaries
        .flatMap((glossary) => glossary.terms)
        .filter(
          (item) => item.translations[one.language] && source.text.toLowerCase().includes(item.text.toLowerCase()),
        )
        .map((item) => ({ from: item.text, to: item.translations[one.language] }))
        .filter((item) => found && !found.text.toLowerCase().includes(item.to.toLowerCase()));
      return { source, segment: found, outdated: !!found && found.sourceText !== source.text, terms };
    });
  };
  const search = (where: Where, query: Query): Match[] =>
    layers
      .filter((one) => (where.in === "layer" ? one.id === where.id : where.in === "everything" || !one.source))
      .flatMap((one) =>
        (texts.get(one.id) ?? []).flatMap((item) => {
          const pieces = cut(item.text, query);
          if (!pieces) return [];
          return {
            segment: item,
            layer: one.id,
            kind: one.kind,
            language: one.language,
            media: one.media,
            mediaName: media(one.media)?.name ?? "",
            project: sampleProject,
            projectName: find(sampleProject)?.project.name ?? "",
            pieces,
          };
        }),
      );
  const filesOf = (batch: Batch) =>
    batch.layers.flatMap((key) => {
      const one = layers.find((item) => item.id === key)!;
      const name = batch.name
        .replace("{project}", find(sampleProject)?.project.name ?? "")
        .replace("{media}", media(one.media)?.name ?? "")
        .replace("{language}", one.language)
        .replace("{date}", "2026-12-26");
      return batch.formats.map((format) => `${batch.folders ? `${one.language}/` : ""}${name}.${format}`);
    });
  const plain = (key: string) => (texts.get(key) ?? []).map((one) => one.text).join("\n");

  const answers = {
    readText: async (ask) => plain(ask.layer),
    exportText: async () => true,
    readLayers: async (key) =>
      layers
        .filter((one) => one.media === key)
        .map((one) => {
          const lines = linesOf(one);
          return {
            ...one,
            segments: (texts.get(one.id) ?? []).length,
            reviewed: (texts.get(one.id) ?? []).filter((item) => item.reviewed).length,
            outdated: lines.filter((line) => line.outdated).length,
            missing: lines.filter((line) => !line.segment).length,
            task: null,
          };
        }),
    async readLayer(key) {
      const one = layers.find((item) => item.id === key);
      const file = one && media(one.media);
      if (!one || !file) return missing();
      const { back, forth } = book(key);
      return {
        layer: one,
        source: layers.find((item) => item.id === one.source) ?? null,
        mediaName: file.name,
        project: sampleProject,
        projectName: find(sampleProject)?.project.name ?? "",
        duration: file.probe.duration ?? 0,
        lines: linesOf(one),
        undo: back.length,
        redo: forth.length,
      };
    },
    mainLayer: async (key) => layers.find((one) => one.media === key && !one.source)?.id ?? null,
    async changeText(key, change) {
      const list = texts.get(key);
      if (!list) return missing();
      const { back } = book(key);
      back.push(list);
      book(key).forth = [];
      const source = layers.find((one) => one.id === key)?.source;
      const next = apply(list, change, (source && texts.get(source)) || []);
      const gone = list.filter((item) => !next.includes(item));
      const came = next.filter((item) => !list.includes(item));
      const edits = history.get(key) ?? [];
      const edit = {
        id: edits.length + 1,
        at: Date.now(),
        what: change.what,
        before: gone,
        after: came,
        undone: false,
      };
      history.set(key, [edit, ...edits]);
      set(key, next);
    },
    async undoText(key, redo) {
      const { back, forth } = book(key);
      const [from, to] = redo ? [forth, back] : [back, forth];
      const last = from.pop();
      if (!last) return null;
      to.push(texts.get(key)!);
      set(key, last);
      return "write";
    },
    async chooseLayer(key) {
      const one = layers.find((item) => item.id === key);
      layers = layers.map((item) =>
        item.language === one?.language && item.kind === one.kind ? { ...item, chosen: item.id === key } : item,
      );
      return changed(undefined);
    },
    async renameLayer(key, name) {
      layers = layers.map((one) => (one.id === key ? { ...one, name } : one));
      return changed(undefined);
    },
    async removeLayer(key) {
      layers = layers.filter((one) => one.id !== key);
      return changed(undefined);
    },
    async translate(_media, ask) {
      const keys = ask.languages.map((language) => {
        const key = layer(id(), "translation", language, { state: "waiting", engine: ask.service ?? ask.model });
        texts.set(key, []);
        return key;
      });
      return changed(keys);
    },
    translateAfter: async () => [],
    async translateAgain(key, only) {
      const one = layers.find((item) => item.id === key);
      if (!one?.source) return missing();
      const source = texts.get(one.source)!;
      set(
        key,
        texts.get(key)!.map((item) => {
          const from = source.find((other) => other.id === item.source);
          return only.includes(item.id) || only.includes(item.source ?? "") || !only.length
            ? { ...item, sourceText: from?.text ?? null }
            : item;
        }),
      );
      return id();
    },
    readGlossaries: async () => structuredClone(glossaries),
    async saveGlossary(glossary) {
      glossaries = [...glossaries.filter((one) => one.id !== glossary.id), glossary];
      return changed(undefined);
    },
    async removeGlossary(key) {
      glossaries = glossaries.filter((one) => one.id !== key);
      return changed(undefined);
    },
    importTerms: async () => 12,
    readChoices: async (key) => choices.get(key) ?? {},
    async setChoices(key, next) {
      choices.set(key, next);
      return changed(undefined);
    },
    openSubtitles: async () => true,
    openedSubtitles: async () => opened,
    async keepSubtitles() {
      opened = null;
      return changed({ media: sampleMedia, layer: sampleText });
    },
    convertSubtitles: async () => true,
    async playSound(key, from, until, speed) {
      clearInterval(playing);
      let at = from;
      playing = setInterval(() => {
        at += 50 * speed;
        const over = until !== null && at >= until;
        if (over) clearInterval(playing);
        tell({ kind: "sound", media: key, at: Math.round(over ? until : at), playing: !over });
        last = { media: key, at: Math.round(at) };
      }, 50);
    },
    async pauseSound() {
      clearInterval(playing);
      if (last) tell({ kind: "sound", ...last, playing: false });
    },
    readSpeakers: async (key) => (key === sampleMedia ? speakers : []),
    async newSpeaker(_key, name) {
      const one: Speaker = { id: id(), name, role: "guest", tone: (speakers.length % 6) + 1 };
      speakers = [...speakers, one];
      return changed(one.id);
    },
    async saveSpeaker(_key, speaker) {
      speakers = speakers.map((one) => (one.id === speaker.id ? speaker : one));
      return changed(undefined);
    },
    async mergeSpeakers(_key, from, into) {
      for (const [key, list] of texts)
        set(
          key,
          list.map((one) => (one.speaker === from ? { ...one, speaker: into } : one)),
        );
      speakers = speakers.filter((one) => one.id !== from);
      return changed(undefined);
    },
    findText: async (where, query) => search(where, query),
    async findFiles(text) {
      const project = find(sampleProject);
      return (project?.media ?? [])
        .filter((one) => one.name.toLowerCase().includes(text.toLowerCase()))
        .map((one) => ({
          media: one.id,
          name: one.name,
          project: sampleProject,
          projectName: project!.project.name,
          duration: one.probe.duration,
        }));
    },
    async replaceText(query, text, segments) {
      for (const key of new Set(segments.map(([layer]) => layer))) {
        const list = texts.get(key)!;
        const picked = segments.map(([, one]) => one);
        const change = (one: Segment) =>
          (cut(one.text, query) ?? [{ text: one.text, hit: false }])
            .map((piece) => (piece.hit ? text : piece.text))
            .join("");
        const pairs = list
          .filter((one) => picked.includes(one.id))
          .map((one): [string, string] => [one.id, change(one)]);
        await answers.changeText(key, { what: "write-all", texts: pairs });
      }
      return segments.length;
    },
    async readEdits(key) {
      const done = history.get(key) ?? [];
      const list = texts.get(key) ?? [];
      if (done.length || list.length < 7 || key !== sampleText) return done;
      const old = (at: number, text: string) => [{ ...list[at], text }];
      return [
        {
          id: 3,
          at: start - 20 * 60_000,
          what: "write",
          before: old(2, list[2].text),
          after: [list[2]],
          undone: false,
        },
        { id: 2, at: start - HOUR, what: "write-all", before: old(4, list[4].text), after: [list[4]], undone: false },
        { id: 1, at: start - 26 * HOUR, what: "speaker", before: [list[5]], after: [list[5]], undone: false },
      ];
    },
    async readDifferences(key) {
      const list = texts.get(key) ?? [];
      const was: [number, string, string][] = [
        [2, "wait", "weight"],
        [4, "sign", "sing"],
        [6, "three", "tree"],
      ];
      return was
        .filter(([at]) => list[at])
        .map(([at, right, wrong]) => ({
          id: list[at].id,
          from: list[at].from,
          before: list[at].text.replace(right, wrong),
          after: list[at].text,
        }));
    },
    restoreText: async () => {},
    hearAgain: async () => id(),
    alignWords: async () => id(),
    otherLanguages: async () => [],
    batchNames: async (batch) => filesOf(batch),
    exportBatch: async (batch) => filesOf(batch).length,
    shareSizes: async () => ({ texts: 312_000, sound: 1_100_000_000, everything: 186_000_000_000 }),
    shareProject: async () => true,
    bringProject: async () => ({ project: sampleProject, name: "Aulas de história oral", media: 22, converted: true }),
    readBackups: async () => backups,
    async setBackupPlan(daily, keep) {
      backups = { ...backups, plan: { ...backups.plan, daily, keep } };
      return changed(undefined);
    },
    async chooseBackupFolder() {
      backups = { ...backups, plan: { ...backups.plan, folder: "/Volumes/Backup/Cuebrook" } };
      return changed(true);
    },
    async backUp() {
      const one = { name: "Cuebrook 2026-12-26 14.20.31.cuebackup", at: start, size: 18_600_000 };
      backups = { ...backups, list: [one, ...backups.list] };
      return changed(one.name);
    },
    async restoreFromBackup() {
      return changed(undefined);
    },
  } satisfies Partial<Library>;
  return answers;
}
