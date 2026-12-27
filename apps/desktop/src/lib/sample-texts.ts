import { sampleContext } from "./sample-context.ts";
import type {
  DubChoice,
  DubState,
  SoundCopy,
  Dispute,
  Backups,
  Batch,
  Change,
  Choices,
  Drawn,
  Edit,
  Glossary,
  Layer,
  LayerView,
  Library,
  LibraryEvent,
  Match,
  Media,
  OpenedSubtitles,
  ProjectView,
  Query,
  Rules,
  Segment,
  RecordingView,
  SoundChoice,
  Speaker,
  Style,
  StyleView,
  Term,
  TextLine,
  Treatment,
  Warning,
  Where,
} from "./library.ts";
import { nothing, presets } from "./treatment.ts";
import { readingSpeed } from "@cuebrook/ui";
import { captionColors } from "./caption-colors.ts";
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
/** The meeting of the drawings. */
const sampleSession = (): RecordingView => {
  const said: [number, number, string, string][] = [
    [1618, 0, "The archive opens at nine tomorrow.", "O arquivo abre às nove amanhã."],
    [1624, 1, "You will need a letter from the council.", "Vocês vão precisar de uma carta da câmara."],
    [1631, 0, "We have the letter. It was signed on Monday.", "Temos a carta. Foi assinada na segunda-feira."],
    [1639, 2, "Then room four, second floor.", "Então sala quatro, segundo andar."],
    [1646, 1, "Some of the boxes were damaged by the flood.", "Algumas caixas foram danificadas pela enchente."],
  ];
  const lines = said.map(([at, who, text, translation]) => ({
    from: at * 1000,
    to: at * 1000 + 4000,
    text,
    who,
    translation,
  }));
  return {
    title: "Reunião com a prefeitura",
    project: sampleProject,
    sources: ["microphone", "computer"],
    live: {
      model: "whisper-base",
      language: null,
      prompt: "",
      interval: 3000,
      to: "pt-BR",
      translator: "hy-mt3-1.8b",
      people: true,
    },
    beat: { at: 1_661_000, paused: false, waiting: false, levels: [[-12], [-18]], lost: [], failed: false },
    marks: [
      { at: 492_000, note: "Horário do arquivo" },
      { at: 1_639_000, note: "Sala quatro" },
    ],
    lines,
    count: lines.length,
    now: { from: 1_657_000, to: 1_660_000, text: "That is exactly what we want to", who: null, translation: null },
    language: "en",
    behind: 900,
    textProblem: null,
  };
};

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
  let remembered = 0;
  let dub: DubChoice = {
    voices: {},
    original: -24,
    rest: 0,
    duck: true,
    separate: true,
    faster: 10,
    texts: {},
    accepted: {},
  };
  let session: RecordingView | null = /[?&]recording/.test(location.hash) ? sampleSession() : null;
  let sound: SoundChoice = { treatment: empty ? nothing : presets.outdoor, beforeText: !empty };
  let treatedWith = sound.treatment;
  let treatments: { id: string; name: string; treatment: Treatment }[] = [];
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
  if (glossaries[1]) {
    const [nato, council, kyiv] = glossaries[1].terms;
    Object.assign(nato, { category: "acronym" });
    Object.assign(council, { category: "organisation" });
    Object.assign(kyiv, { category: "place" });
    glossaries[1].terms.push({
      ...term("Elena Varga", "keep"),
      category: "official",
      office: {
        title: { "pt-BR": "Ministra das Águas", en: "Minister of Water" },
        since: "2025-03-14",
        checked: "2026-08-20",
        source: "Diário oficial, edição 212",
      },
    });
  }
  const choices = new Map<string, Choices>();
  if (!empty) choices.set(sampleProject, { notes: "Pedir à Lúcia a lista dos moradores de 1987." });
  const plainStyle: Style = {
    font: "Archivo",
    size: 44,
    bold: true,
    italic: false,
    side: "center",
    color: captionColors.colors[0].value,
    opacity: 100,
    outline: 0,
    outlineColor: captionColors.grounds[1].value,
    shadow: 0,
    background: captionColors.grounds[0].value,
    backgroundOpacity: 78,
    spacing: 0,
    lineHeight: 1.35,
    spot: "bottom",
    margin: 6,
    sides: 10,
    mode: "sentence",
    highlight: captionColors.lights[0].value,
    animation: "none",
    entrance: 120,
    bySpeaker: false,
  };
  const ready: StyleView[] = [
    { id: "documentary", name: "", style: plainStyle },
    {
      id: "cinema",
      name: "",
      style: { ...plainStyle, background: null, color: captionColors.colors[1].value, shadow: 60 },
    },
    { id: "outline", name: "", style: { ...plainStyle, background: null, outline: 4, size: 48 } },
    { id: "highlight", name: "", style: { ...plainStyle, background: null, outline: 3, size: 56, mode: "highlight" } },
    {
      id: "speakers",
      name: "",
      style: {
        ...plainStyle,
        background: captionColors.grounds[2].value,
        color: captionColors.colors[2].value,
        bySpeaker: true,
      },
    },
  ];
  let ownStyles: StyleView[] = empty
    ? []
    : [{ id: "rio", name: "Rio, trailer", style: { ...plainStyle, background: captionColors.grounds[3].value } }];
  let style = plainStyle;
  let rules: Rules = {
    line: 42,
    lines: 2,
    speed: 17,
    shortest: 1000,
    longest: 7000,
    gap: 80,
    split: true,
    meaning: true,
    pauses: true,
    overlaps: true,
  };
  let accepted: string[] = [];
  let videoFolder: string | null = null;
  const captionsOf = (text: Layer) => `captions ${text.id}`;
  const cueWarnings = (cues: Segment[]): Warning[] =>
    cues
      .flatMap((cue): Warning[] => {
        const fast = readingSpeed(cue.text, cue.to - cue.from);
        const long = Math.max(...cue.text.split("\n").map((line) => line.length));
        return [
          ...(fast > rules.speed + 1 ? [{ id: cue.id, fault: "fast" as const, value: fast, simple: true }] : []),
          ...(long > rules.line ? [{ id: cue.id, fault: "line" as const, value: long, simple: true }] : []),
        ];
      })
      .filter((one) => !accepted.includes(`${one.id} ${one.fault}`));
  /** Cuts at the middle, that is enough to build the screens. The core does it by meaning. */
  const makeCues = (text: Layer) =>
    (texts.get(text.id) ?? []).map((one, at) => {
      // One of them is long and leaves too soon, so the check has something to say.
      if (at === 4) return { ...one, id: id(), source: one.id, reviewed: false, locked: false, to: one.from + 2_600 };
      const list = one.text.split(" ");
      const half = Math.ceil(list.length / 2);
      const lines = one.text.length > 38 ? `${list.slice(0, half).join(" ")}\n${list.slice(half).join(" ")}` : one.text;
      return { ...one, id: id(), text: lines, source: one.id, reviewed: false, locked: false, to: one.to - 60 };
    });
  /** A drawing by the page, so the screens can be looked at without the core. */
  const paint = (text: string, look: Style, width: number, height: number): Drawn | null => {
    if (!text.trim()) return null;
    const canvas = document.createElement("canvas");
    const pen = canvas.getContext("2d")!;
    const size = (look.size * Math.min(width, height)) / 1080;
    const font = `${look.italic ? "italic " : ""}${look.bold ? 700 : 400} ${size}px ${look.font}, sans-serif`;
    pen.font = font;
    const lines = text.split("\n");
    const line = size * look.lineHeight;
    const pad = size * 0.4;
    canvas.width = Math.ceil(Math.max(...lines.map((one) => pen.measureText(one).width)) + pad * 2);
    canvas.height = Math.ceil(line * lines.length + pad);
    if (look.background) {
      pen.globalAlpha = look.backgroundOpacity / 100;
      pen.fillStyle = look.background;
      pen.fillRect(0, 0, canvas.width, canvas.height);
      pen.globalAlpha = 1;
    }
    pen.font = font;
    pen.textAlign = "center";
    pen.textBaseline = "middle";
    lines.forEach((one, at) => {
      const y = pad / 2 + line * (at + 0.5);
      if (look.outline) {
        pen.strokeStyle = look.outlineColor;
        pen.lineWidth = (look.outline * 2 * Math.min(width, height)) / 1080;
        pen.strokeText(one, canvas.width / 2, y);
      }
      pen.fillStyle = look.color;
      pen.fillText(one, canvas.width / 2, y);
    });
    const edge = (height * look.margin) / 100;
    const y = { top: edge, middle: (height - canvas.height) / 2, bottom: height - edge - canvas.height }[look.spot];
    return { x: (width - canvas.width) / 2, y, width: canvas.width, height: canvas.height, image: canvas.toDataURL() };
  };
  let last: { media: string; copy: SoundCopy; at: number } | null = null;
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
        // Only the page that compares them needs more than one transcript.
        .flatMap((one) =>
          one.kind === "transcript" && location.hash.includes("/results") ? [one, { ...one, chosen: false }] : [one],
        )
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
    async playSound(key, from, until, speed, copy) {
      clearInterval(playing);
      let at = from;
      playing = setInterval(() => {
        at += 50 * speed;
        const over = until !== null && at >= until;
        if (over) clearInterval(playing);
        tell({ kind: "sound", media: key, copy, at: Math.round(over ? until : at), playing: !over });
        last = { media: key, copy, at: Math.round(at) };
      }, 50);
    },
    async pauseSound() {
      clearInterval(playing);
      if (last) tell({ kind: "sound", ...last, playing: false });
    },
    readSpeakers: async (key) => (key === sampleMedia ? speakers : []),
    readDevices: async () =>
      empty
        ? []
        : [
            { id: "one", name: "Shure MV7", from: "microphone", default: true },
            { id: "two", name: "MacBook Pro", from: "microphone", default: false },
            { id: "computer", name: "", from: "computer", default: true },
          ],
    trySources: async () => {},
    readLevels: async () => [[-22], [-34]],
    async startRecording(ask) {
      session = { ...sampleSession(), title: ask.title, live: ask.live, marks: [] };
      return changed(undefined);
    },
    readRecording: async (after) =>
      session && {
        ...session,
        lines: session.lines.slice(after),
        count: session.lines.length,
      },
    async pauseRecording(paused) {
      if (session) session = { ...session, beat: { ...session.beat, paused } };
      tell({ kind: "recording" });
    },
    setRecordingGain: async () => {},
    async markRecording(at, note) {
      if (!session) return;
      const mark = { at: at ?? session.beat.at, note };
      session = { ...session, marks: [...session.marks.filter((one) => one.at !== mark.at), mark] };
      tell({ kind: "said" });
    },
    async finishRecording() {
      session = null;
      return changed(sampleMedia);
    },
    async dropRecording() {
      session = null;
      tell({ kind: "recording" });
    },
    eraseRecording: async () => changed(undefined),
    readLeftRecordings: async () => [],
    recoverRecording: async () => sampleMedia,
    forgetRecording: async () => {},
    openCaptions: async () => {},
    closeCaptions: async () => {},
    dragCaptions: async () => {},
    nudgeCaptions: async () => {},
    fitCaptions: async () => {},
    showMain: async () => {},
    async renameMedia(key, name) {
      const one = media(key);
      if (one) one.name = name;
      return changed(undefined);
    },
    ...sampleContext({
      empty,
      id,
      changed,
      segments: (key) => texts.get(key) ?? [],
      write: (key, segment, text) => {
        texts.set(
          key,
          (texts.get(key) ?? []).map((one) => (one.id === segment ? { ...one, text } : one)),
        );
        tell({ kind: "text", layer: key });
      },
      speakers: () => speakers,
      layers: () => layers,
      add: (glossary) => (glossaries = [...glossaries, glossary]),
    }),
    async readDub() {
      const list = (texts.get(layers.find((one) => one.kind === "translation")?.id ?? "") ?? []).slice(0, 7);
      const states: DubState[] = ["fits", "fits", "fits", "faster", "long", "fits", "waiting"];
      return {
        choice: dub,
        lines: list.map((one, at) => {
          const [room, state] = [one.to - one.from, states[at]];
          const length = Math.round(room * (state === "long" ? 1.18 : 0.93));
          return {
            segment: one.id,
            from: one.from,
            to: one.to,
            room,
            speaker: speakers[at % 2]?.id ?? null,
            text: dub.texts[one.id] ?? one.text,
            ownText: one.id in dub.texts,
            voice: at % 2 ? "M1" : "F1",
            state: dub.accepted[one.id] ? "over" : state,
            natural: state === "waiting" ? null : length,
            length: state === "waiting" ? null : length,
            speed: state === "waiting" ? null : state === "faster" ? 1060 : 1000,
            doubtful: false,
          };
        }),
        voices: { ...Object.fromEntries(speakers.map((one, at) => [one.id, at % 2 ? "M1" : "F1"])), ...dub.voices },
        ready: ["F1", "M1", "F2", "M2", "F3", "M3", "F4", "M4", "F5", "M5"],
        speaks: true,
        installed: true,
        separates: true,
        mixed: true,
      };
    },
    async setDub(_layer, choice) {
      dub = choice;
      return changed(undefined);
    },
    makeDub: async () => changed(id()),
    saveDub: async () => id(),
    async readSound(key) {
      const length = find(sampleProject)?.media.find((one) => one.id === key)?.probe.duration ?? 60_000;
      const part = (from: number, to: number): [number, number] => [Math.round(length * from), Math.round(length * to)];
      const silences = empty ? [] : [part(0.3, 0.335), part(0.61, 0.665), part(0.8, 0.8005)];
      return {
        choice: sound,
        heard: empty
          ? null
          : {
              level: { peak: -3.1, loudness: -24.6 },
              silences,
              speech: [part(0.128, 0.3), part(0.335, 0.61), part(0.665, 0.8), part(0.8005, 1)],
              noises: [
                { kind: "wind", places: [part(0.2, 0.24), part(0.48, 0.555), part(0.84, 0.89)] },
                { kind: "traffic", places: [part(0.1, 0.11)] },
                { kind: "hum", places: [part(0, 1)], hertz: 60 },
              ],
            },
        treated: empty
          ? null
          : {
              treatment: treatedWith,
              map: {
                pieces: [
                  { from: 0, to: silences[0][0], at: 0 },
                  { from: silences[0][1], to: length, at: silences[0][0] },
                ],
                speed: 1000,
              },
              level: { peak: -1, loudness: -16 },
            },
        treatedLength: empty ? null : length - (silences[0][1] - silences[0][0]),
        channels: 2,
        saved: treatments,
        separates: true,
      };
    },
    async setSound(_key, choice) {
      sound = choice;
      return changed(undefined);
    },
    listenToSound: async () => changed(id()),
    async treatSound() {
      treatedWith = sound.treatment;
      return changed(id());
    },
    dropTreated: async () => changed(undefined),
    saveSound: async (_key, _treatment, parts) => parts.length,
    async saveTreatment(name, treatment) {
      treatments = [...treatments, { id: id(), name, treatment }];
      return changed(undefined);
    },
    async removeTreatment(key) {
      treatments = treatments.filter((one) => one.id !== key);
      return changed(undefined);
    },
    readTreatedWaveform: async (_key, _from, _to, width) =>
      Array.from({ length: width }, (_, at): [number, number] => {
        const high = Math.round(20 + 90 * Math.abs(Math.sin(at / 9) * Math.sin(at / 31)));
        return [-high, high];
      }),
    async compareTranscripts() {
      const said: [number, string, string[], number | null, Dispute["matter"]][] = [
        [872, "not", ["wait", "weight", "wait"], 0, "other"],
        [879, "was", ["sluiced", "slowest", "sluiced"], 0, "other"],
        [894, "since", ["eighty-seven", "1987", "87"], null, "number"],
        [1267, "the", ["floodgate", "flood gates", "fluggate"], null, "other"],
        [1350, "said", ["Lúcia Prado", "Lucia Prato", "Luzia Pardo"], null, "name"],
        [2747, "", ["", "Thank you. Thank you.", ""], 0, "other"],
      ];
      const one = (layer: string, model: string, service: string | null, took: number, sure: number | null) => ({
        layer,
        model,
        service,
        language: "en",
        chosen: layer === "1",
        took: took * 1000,
        sure,
        alone: said.length - 2,
        names: 2,
      });
      return {
        results: [
          one("1", "whisper-large-v3-turbo", null, 838, 0.93),
          one("2", "whisper-base", null, 281, 0.9),
          one("3", "nova-3", "deepgram", 72, null),
        ],
        disputes: said.map(([at, before, words, most, matter]) => ({
          from: at * 1000,
          to: at * 1000 + 900,
          before,
          said: words,
          most,
          matter,
        })),
        names: 3,
      };
    },
    async settleTranscripts(_media, _layers, choices) {
      return changed(choices.length);
    },
    async readVoices(key) {
      const list = key === sampleMedia ? (texts.get(sampleText) ?? []).filter((one) => one.speaker) : [];
      const turns = list.map((one) => ({ from: one.from, to: one.to, speaker: one.speaker! }));
      const [first, second] = [turns[2], turns.find((one) => one.speaker !== turns[2]?.speaker)];
      const together =
        first && second
          ? [
              {
                from: first.to - 600,
                to: first.to,
                first: first.speaker,
                second: second.speaker,
                interruption: true,
              },
            ]
          : [];
      const changes = turns.filter((one, at) => at > 0 && turns[at - 1].speaker !== one.speaker).length;
      return { turns, together, changes, remembered, ready: true };
    },
    findSpeakers: async () => changed(id()),
    async forgetVoices() {
      remembered = 0;
      return changed(undefined);
    },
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
    async makeCaptions(key) {
      const text = layers.find((one) => one.id === key)!;
      const name = captionsOf(text);
      if (!texts.has(name)) {
        texts.set(name, makeCues(text));
        layers.push({ ...text, id: name, kind: "subtitles", source: text.id, engine: "", state: null });
      }
      return changed(name);
    },
    captionStates: async (key) =>
      layers
        .filter((one) => one.media === key && one.kind !== "subtitles" && one.chosen && texts.get(one.id)?.length)
        .map((one) => {
          const cues = texts.get(captionsOf(one));
          return {
            text: one.id,
            layer: cues ? captionsOf(one) : null,
            language: one.language,
            cues: cues?.length ?? 0,
            warnings: cueWarnings(cues ?? []).length,
          };
        }),
    async readCaptions(key) {
      const one = layers.find((item) => item.id === key);
      const file = one && media(one.media);
      if (!one || !file) return missing();
      const { back, forth } = book(key);
      const cues = texts.get(key)!;
      return {
        layer: one,
        text: layers.find((item) => item.id === one.source)!,
        rules,
        style,
        cues,
        warnings: cueWarnings(cues),
        behind: 0,
        mediaName: file.name,
        duration: file.probe.duration ?? 0,
        undo: back.length,
        redo: forth.length,
      };
    },
    followText: async () => 0,
    keepCaptions: async () => {},
    async setRules(key, next) {
      rules = next;
      tell({ kind: "text", layer: key });
    },
    async fixCaptions(key, only) {
      const cues = texts.get(key)!;
      const found = cueWarnings(cues).filter(
        (one) => !only.length || only.some(([cue, fault]) => cue === one.id && fault === one.fault),
      );
      accepted = [...accepted, ...found.map((one) => `${one.id} ${one.fault}`)];
      tell({ kind: "text", layer: key });
      return found.length;
    },
    async readSolution(key, cue) {
      const one = texts.get(key)!.find((item) => item.id === cue);
      return one ? { from: one.from, to: one.to + 700, text: one.text, speed: 15 } : null;
    },
    async acceptCaption(key, cue, fault) {
      accepted = [...accepted, `${cue} ${fault}`];
      tell({ kind: "text", layer: key });
    },
    async setStyle(key, next) {
      style = next;
      tell({ kind: "text", layer: key });
    },
    readStyles: async () => ({ ready, own: ownStyles }),
    async saveStyle(key, name, next) {
      ownStyles = [...ownStyles.filter((one) => one.id !== key), { id: key, name, style: next }];
      return changed(undefined);
    },
    async removeStyle(key) {
      ownStyles = ownStyles.filter((one) => one.id !== key);
      return changed(undefined);
    },
    readFonts: async () => ["Archivo", "Arial", "Georgia", "Helvetica"],
    async drawCaption(key, _beside, look, at, width, height) {
      const cue = texts.get(key)?.findLast((one) => one.from <= at);
      return cue && cue.to > at ? paint(cue.text, look ?? style, width, height) : null;
    },
    drawSample: async (text, _language, look, _at, width, height) => paint(text, look, width, height),
    readVideo: async (key) => {
      const picture = media(key)?.probe.video;
      return {
        codec: "h264",
        width: picture?.width ?? 1920,
        height: picture?.height ?? 1080,
        rate: [25, 1],
        bitRate: 24_000_000,
        hdr: false,
        copiesMp4: true,
        encoders: [
          { codec: "h264", name: "VideoToolbox", hardware: true },
          { codec: "hevc", name: "VideoToolbox", hardware: true },
          { codec: "av1", name: "SVT-AV1", hardware: false },
        ],
        folder: videoFolder,
        free: 212_000_000_000,
        extras: [],
        dubs: [],
      };
    },
    async chooseVideoFolder() {
      videoFolder = "/Volumes/Edicao/Rio/Entregas";
      return true;
    },
    openVideoFolder: async () => {},
    chooseSound: async () => true,
    renderVideo: async (ask) => (ask.how === "burned" ? ask.languages : [ask]).map(() => id()),
    renderSample: async () => ({ pace: 180, bitRate: 18_000_000 }),
    sampleAddress: () => null,
    filmAddress: () => null,
    playsFilms: () => true,
    frameAddress: () => null,
  } satisfies Partial<Library>;
  return answers;
}
