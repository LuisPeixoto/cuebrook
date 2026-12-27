import {
  Button,
  Checkbox,
  Chip,
  CueRow,
  EmptyState,
  fill,
  formatTime,
  IconButton,
  Notice,
  Panel,
  readingSpeed,
  RowList,
  Segmented,
  Select,
  Slider,
  TextArea,
  TextField,
} from "@cuebrook/ui";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useKeyNames, useKeys, useSettings } from "../../lib/desk-settings.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { CaptionView, Change, Media, Rules, Segment } from "../../lib/library.ts";
import { go, hrefOf } from "../../lib/router.ts";
import { useShortcuts } from "../../lib/shortcuts.ts";
import { useSound, useSpot, type Spot } from "../../lib/sound.ts";
import { parseTime } from "../../lib/time.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { EditorTimeline } from "./EditorTimeline.tsx";
import { Film } from "./Film.tsx";
import { Rows } from "./Rows.tsx";

/** The subtitles of a file in one language: made when they are first opened, and in step with their text from then on. */
export function useCaptions(media: string, language: string | null) {
  const { library, run } = useDesk();
  const { settings } = useSettings();
  const states = useRead((library) => library.captionStates(media), `captions ${media}`, "library", "text");
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library").value;
  const state = states.value?.find((one) => one.language === language) ?? states.value?.[0];
  const text = state && !state.layer ? state.text : null;
  const making = useRef<string | null>(null);
  useEffect(() => {
    if (!text || making.current === text) return;
    making.current = text;
    void run(async () => {
      const styles = await library.readStyles();
      const style = [...styles.ready, ...styles.own].find((one) => one.id === settings.captionStyle)?.style;
      await library.makeCaptions(text, style ?? null);
    }).finally(() => (making.current = null));
  }, [library, run, text, settings.captionStyle]);
  const view = useRead(
    async (library) => (state?.layer ? library.readCaptions(state.layer) : null),
    `captions of ${state?.layer}`,
    "text",
    "library",
  );
  // A change in the text goes to its subtitles by itself. Only where a person worked it waits for them.
  const [waiting, setWaiting] = useState(0);
  const behind = view.value?.behind ?? 0;
  const id = view.value?.layer.id;
  useEffect(() => {
    if (!id || !behind) return setWaiting(0);
    void run(() => library.followText(id, false)).then((left) => setWaiting(left ?? 0));
  }, [library, run, id, behind]);
  return { states: states.value, file, view: view.value, problem: states.problem ?? view.problem, waiting };
}

export function Captions({ media, query }: { media: string; query: URLSearchParams }) {
  const text = useText();
  const t = text.captions;
  const words = useWords();
  const { states, file, view, problem, waiting } = useCaptions(media, query.get("language"));
  if (states && !states.length) return <NoCaptions media={media} />;
  if (!states || !file || !view) return <Reading problem={problem} />;
  return (
    <Editor
      key={view.layer.id}
      file={file}
      view={view}
      waiting={waiting}
      languages={
        <Select
          label={text.translation.language}
          hideLabel
          value={view.layer.language}
          onChange={(event) => go({ page: "media", media, step: "captions" }, { language: event.target.value })}
          options={states.map((one) => ({ value: one.language, label: words.language(one.language) }))}
        />
      }
      at={Number(query.get("at") ?? NaN)}
      title={t.title}
    />
  );
}

export function NoCaptions({ media }: { media: string }) {
  const text = useText();
  return (
    <div className="alone">
      <h1 className="cb-hidden">{text.captions.title}</h1>
      <EmptyState
        title={text.translation.noText}
        actions={
          <Button variant="primary" href={hrefOf({ page: "transcribe" }, { media })}>
            {text.transcribe.title}
          </Button>
        }
      >
        {text.captions.empty}
      </EmptyState>
      <Ready />
    </div>
  );
}

function Editor(props: {
  file: Media;
  view: CaptionView;
  waiting: number;
  languages: React.ReactNode;
  at: number;
  title: string;
}) {
  const { file, view, waiting, languages, at: wanted, title } = props;
  const text = useText();
  const t = text.captions;
  const e = text.editor;
  const words = useWords();
  const keyNames = useKeyNames();
  const { library, run } = useDesk();
  const { layer, cues, rules } = view;
  const media = file.id;
  const [chosen, setChosen] = useState<string | null>(
    () => (Number.isFinite(wanted) ? cues.findLast((one) => one.from <= wanted)?.id : null) ?? null,
  );
  const [size, setSize] = useState("normal");
  const [said, setSaid] = useState("");
  const index = Math.max(
    0,
    cues.findIndex((one) => one.id === chosen),
  );
  const cue = cues[index] as Segment | undefined;
  const sound = useSound(media, Number.isFinite(wanted) ? wanted : (cue?.from ?? 0));
  const speakers = useRead((library) => library.readSpeakers(media), `speakers ${media}`, "library", "text").value;
  const passages = useRead((library) => library.readLayer(view.text.id), `text ${view.text.id}`, "text").value;
  const cursor = useRef<number | null>(null);
  const turn = useRef<Promise<unknown>>(Promise.resolve());
  const change = useCallback(
    (what: Change) => (turn.current = turn.current.then(() => run(() => library.changeText(layer.id, what)))),
    [library, run, layer.id],
  );
  const undo = (redo: boolean) => (turn.current = turn.current.then(() => run(() => library.undoText(layer.id, redo))));
  const choose = (one: Segment) => {
    setChosen(one.id);
    sound.seek(one.from + 1);
  };
  const move = (step: number) => {
    const next = cues[Math.min(cues.length - 1, Math.max(0, index + step))];
    if (next && next !== cue) choose(next);
  };
  const now = useSpot(
    sound,
    useCallback((spot: Spot) => (spot.playing ? cues.findLast((one) => one.from <= spot.at)?.id : undefined), [cues]),
  );
  useEffect(() => {
    const field = document.activeElement?.closest("textarea, input[type=text], input:not([type])");
    if (now && !field) setChosen(now);
  }, [now]);
  const split = () => {
    if (!cue) return;
    const place = cursor.current ?? Math.round([...cue.text].length / 2);
    (document.activeElement as HTMLElement | null)?.blur();
    void change({ what: "split", id: cue.id, at: place });
  };
  const join = () => cue && cues[index + 1] && void change({ what: "join", ids: [cue.id, cues[index + 1].id] });
  const time = (edge: "from" | "to") => {
    if (!cue) return;
    const place = Math.round(sound.now().at);
    const [from, to] = edge === "from" ? [place, cue.to] : [cue.from, place];
    if (from < to) void change({ what: "time", id: cue.id, from, to });
  };
  const approve = () => {
    if (!cue) return;
    (document.activeElement as HTMLElement | null)?.blur();
    void change({ what: "mark", ids: [cue.id], reviewed: true, locked: true });
    move(1);
  };
  /** One picture back or forward, with the sound stopped. */
  const step = (by: number) => {
    const rate = file.probe.video?.frameRate;
    const length = rate ? (1000 * rate[1]) / rate[0] : 40;
    if (sound.now().playing) sound.pause();
    sound.seek((Math.round(sound.now().at / length) + by) * length + 1);
  };
  useShortcuts(useKeys(), {
    playPause: () => sound.toggle(),
    back: () => sound.seek(sound.now().at - 2_000),
    repeat: () => cue && sound.play(cue.from, cue.to),
    frameBack: () => step(-1),
    frameForward: () => step(1),
    next: () => move(1),
    previous: () => move(-1),
    approve,
    split,
    join,
    start: () => time("from"),
    end: () => time("to"),
    undo: () => void undo(false),
    redo: () => void undo(true),
    export: () => go({ page: "media", media, step: "export" }),
  });
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
      if (target.closest("input, textarea, select, dialog, [role=slider], [role=separator]")) return;
      if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
      event.preventDefault();
      move(event.key === "ArrowDown" ? 1 : -1);
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  });
  const tracks = useMemo(
    () => [
      {
        id: "cues",
        label: layer.language.toUpperCase(),
        tone: 2,
        cues: cues.map((one) => ({ id: one.id, start: one.from, end: one.to, label: one.text })),
      },
      {
        id: "speech",
        label: t.speech,
        tone: 3,
        cues: (passages?.lines ?? []).flatMap((line) =>
          line.segment
            ? [{ id: line.segment.id, start: line.segment.from, end: line.segment.to, label: line.segment.text }]
            : [],
        ),
      },
    ],
    [cues, passages, layer.language, t.speech],
  );
  const adjust = async () => {
    const count = await run(() => library.fixCaptions(layer.id, []));
    if (count !== undefined) setSaid(words.count(count, t.fixed));
  };
  const spoken = passages?.lines.find((line) => line.segment?.id === cue?.source)?.segment?.id;
  const place = { page: "media", media } as const;
  const toLanguage = { language: layer.language };
  return (
    <div className="editor">
      <h1 className="cb-hidden">{`${view.mediaName}, ${title}`}</h1>
      <div className="text-tools">
        {languages}
        <IconButton
          icon="undo"
          label={`${text.translation.undo}, ${keyNames("undo")}`}
          disabled={!view.undo}
          onClick={() => undo(false)}
        />
        <IconButton
          icon="redo"
          label={`${text.translation.redo}, ${keyNames("redo")}`}
          disabled={!view.redo}
          onClick={() => undo(true)}
        />
        <Button
          icon="cut"
          disabled={!cue || cue.locked}
          onMouseDown={(event) => event.preventDefault()}
          onClick={split}
        >
          {e.split}
        </Button>
        <Button icon="join" disabled={!cue || cue.locked || index === cues.length - 1} onClick={join}>
          {e.join}
        </Button>
        <Button icon="spark" title={t.adjustHint} disabled={!view.warnings.some((one) => one.simple)} onClick={adjust}>
          {t.adjust}
        </Button>
        <Button icon="edit" href={hrefOf({ ...place, step: "style" }, toLanguage)}>
          {t.style}
        </Button>
        <span className="end cb-row">
          <span role="status" className="quiet text-small">
            {said}
          </span>
          <Button
            icon={view.warnings.length ? "warn" : "check"}
            variant={view.warnings.length ? "danger" : "secondary"}
            href={hrefOf({ ...place, step: "check" }, toLanguage)}
          >
            {view.warnings.length ? words.count(view.warnings.length, t.check) : t.noWarnings}
          </Button>
          <Button variant="primary" icon="up" href={hrefOf({ ...place, step: "export" })}>
            {text.steps.export}
          </Button>
        </span>
      </div>
      {waiting > 0 && (
        <Notice
          tone="warning"
          title={t.behind}
          actions={
            <>
              <Button onClick={() => run(() => library.keepCaptions(layer.id))}>{t.keep}</Button>
              <Button variant="strong" onClick={() => run(() => library.followText(layer.id, true))}>
                {t.follow}
              </Button>
            </>
          }
        >
          {words.count(waiting, t.behindBody)}
        </Notice>
      )}
      <div className="captions" data-size={size}>
        <div className="table-box" data-scroll>
          <RowList label={title}>
            <Rows items={cues} keyOf={(one) => one.id} active={cue?.id} guess={64}>
              {(one, at) => (
                <CueRow
                  index={at + 1}
                  start={one.from}
                  end={one.to}
                  text={one.text}
                  limit={rules.speed + 1}
                  selected={one === cue}
                  onSelect={() => choose(one)}
                />
              )}
            </Rows>
          </RowList>
        </div>
        <div className="stage">
          <Film
            media={file}
            sound={sound}
            overlay={{ layer: layer.id, version: `${view.undo} ${view.redo} ${JSON.stringify(view.style)}` }}
          />
          <div className="line">
            <span className="cb-row">
              <IconButton
                icon="chevron-left"
                label={`${text.shortcuts.actions.frameBack}, ${keyNames("frameBack")}`}
                onClick={() => step(-1)}
              />
              <IconButton
                icon="chevron-right"
                label={`${text.shortcuts.actions.frameForward}, ${keyNames("frameForward")}`}
                onClick={() => step(1)}
              />
              <Moment sound={sound} file={file} />
            </span>
            <Segmented
              label={t.size}
              value={size}
              onChange={setSize}
              options={[
                { value: "normal", label: text.steps.video },
                { value: "large", label: t.large },
              ]}
            />
          </div>
          {cue && (
            <One
              key={cue.id}
              cue={cue}
              number={index + 1}
              rules={rules}
              speakers={(speakers ?? []).map((one) => ({ value: one.id, label: one.name }))}
              onChange={change}
              onPlace={(place) => (cursor.current = place)}
            />
          )}
        </div>
        <RulesPanel key={JSON.stringify(rules)} view={view} />
      </div>
      <EditorTimeline
        sound={sound}
        duration={view.duration}
        onStep={move}
        onPick={(track, id) => {
          if (track === "cues") return choose(cues.find((one) => one.id === id)!);
          const one = passages?.lines.find((line) => line.segment?.id === id)?.segment;
          if (one) sound.play(one.from, one.to);
        }}
        tracks={tracks.map((track) => ({ ...track, active: track.id === "cues" ? cue?.id : spoken }))}
        end={
          <Button className="only-narrow" variant="primary" onClick={approve}>
            {e.approve}
          </Button>
        }
      />
      <Ready />
    </div>
  );
}

function Moment({ sound, file }: { sound: ReturnType<typeof useSound>; file: Media }) {
  const t = useText().captions;
  const words = useWords();
  const at = useSpot(sound, (spot) => spot.at);
  const rate = file.probe.video?.frameRate;
  const fps = rate ? rate[0] / rate[1] : null;
  return (
    <span className="cb-row">
      <strong className="numbers">{formatTime(at, true)}</strong>
      {fps && (
        <span className="quiet text-small">
          {fill(t.frame, { number: words.number(Math.floor((at * fps) / 1000)), fps: words.number(fps, 2) })}
        </span>
      )}
    </span>
  );
}

/** One subtitle: its times, its lines and how it reads. */
function One(props: {
  cue: Segment;
  number: number;
  rules: Rules;
  speakers: { value: string; label: string }[];
  onChange: (change: Change) => Promise<unknown>;
  onPlace: (at: number | null) => void;
}) {
  const { cue, number, rules, speakers, onChange, onPlace } = props;
  const text = useText();
  const t = text.captions;
  const words = useWords();
  const [draft, setDraft] = useState(cue.text);
  const saved = useRef(cue.text);
  // An undo, or a split, changes it from outside.
  useEffect(() => {
    if (cue.text !== saved.current) {
      saved.current = cue.text;
      setDraft(cue.text);
    }
  }, [cue.text]);
  const latest = useRef(() => {});
  useEffect(() => {
    latest.current = () => {
      if (draft === saved.current) return;
      saved.current = draft;
      void onChange({ what: "write", id: cue.id, text: draft });
    };
  });
  useEffect(() => {
    if (draft === saved.current) return;
    const timer = setTimeout(() => latest.current(), 1_500);
    return () => clearTimeout(timer);
  }, [draft]);
  useEffect(() => () => latest.current(), []);
  const lines = draft.split("\n").filter((line) => line.trim());
  const longest = Math.max(0, ...lines.map((line) => [...line].length));
  const speed = readingSpeed(draft, cue.to - cue.from);
  const good = (ok: boolean) => (ok ? ("positive" as const) : ("negative" as const));
  const seconds = (cue.to - cue.from) / 1000;
  return (
    <Panel title={fill(t.cue, { number: words.number(number) })}>
      <CueTimes key={`${cue.from} ${cue.to}`} cue={cue} onChange={onChange} />
      <TextArea
        label={text.editor.text}
        rows={3}
        dir="auto"
        disabled={cue.locked}
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        onSelect={(event) => {
          const { value, selectionStart } = event.currentTarget;
          onPlace([...value.slice(0, selectionStart)].length);
        }}
        onBlur={() => latest.current()}
        onFocus={() => onPlace(null)}
      />
      <div className="chips">
        <Chip tone={good(lines.length <= rules.lines)}>{words.count(lines.length, t.lineCount)}</Chip>
        <Chip tone={good(longest <= rules.line)}>{fill(t.longest, { count: longest })}</Chip>
        <Chip tone={good(speed <= rules.speed + 1)}>{fill(t.perSecond, { count: speed })}</Chip>
        <Chip tone={good(cue.to - cue.from >= rules.shortest && cue.to - cue.from <= rules.longest)}>
          {fill(t.onScreen, { seconds: words.number(seconds, 2) })}
        </Chip>
      </div>
      <div className="pair">
        <Select
          label={text.editor.speaker}
          value={cue.speaker ?? ""}
          onChange={(event) => void onChange({ what: "speaker", ids: [cue.id], speaker: event.target.value || null })}
          options={[{ value: "", label: text.editor.noSpeaker }, ...speakers]}
        />
        <Select
          label={text.editor.state}
          value={cue.locked ? "approved" : cue.reviewed ? "reviewed" : "pending"}
          onChange={(event) =>
            void onChange({
              what: "mark",
              ids: [cue.id],
              reviewed: event.target.value !== "pending",
              locked: event.target.value === "approved",
            })
          }
          options={(["pending", "reviewed", "approved"] as const).map((value) => ({
            value,
            label: text.editor.states[value],
          }))}
        />
      </div>
    </Panel>
  );
}

function CueTimes({ cue, onChange }: { cue: Segment; onChange: (change: Change) => Promise<unknown> }) {
  const t = useText();
  const [start, setStart] = useState(() => formatTime(cue.from, true));
  const [end, setEnd] = useState(() => formatTime(cue.to, true));
  const [from, to] = [parseTime(start), parseTime(end)];
  const wrong = from === null || to === null || from >= to;
  const save = () => {
    if (!wrong && (from !== cue.from || to !== cue.to)) void onChange({ what: "time", id: cue.id, from, to });
  };
  const field = (label: string, value: string, set: (value: string) => void) => (
    <TextField
      label={label}
      value={value}
      disabled={cue.locked}
      onChange={(event) => set(event.target.value)}
      onBlur={save}
      onKeyDown={(event) => event.key === "Enter" && save()}
    />
  );
  return (
    <>
      <div className="pair">
        {field(t.captions.enters, start, setStart)}
        {field(t.captions.leaves, end, setEnd)}
      </div>
      {wrong && (
        <p role="alert" className="text-small">
          {t.editor.badTime}
        </p>
      )}
    </>
  );
}

function RulesPanel({ view }: { view: CaptionView }) {
  const text = useText();
  const t = text.captions;
  const words = useWords();
  const { library, run } = useDesk();
  const [rules, setRules] = useState(view.rules);
  const [busy, setBusy] = useState(false);
  const set = (part: Partial<Rules>) => setRules({ ...rules, ...part });
  const seconds = (value: number) => fill(t.seconds, { count: words.number(value / 1000, 1) });
  const box = (name: "split" | "meaning" | "pauses" | "overlaps", hint?: string) => (
    <Checkbox label={t.rules[name]} hint={hint} checked={rules[name]} onChange={(on) => set({ [name]: on })} />
  );
  const save = async () => {
    setBusy(true);
    await run(() => library.setRules(view.layer.id, rules, true));
    setBusy(false);
  };
  return (
    <Panel title={t.rulesTitle}>
      <Slider label={t.rules.line} min={16} max={60} value={rules.line} onChange={(line) => set({ line })} />
      <Slider label={t.rules.lines} min={1} max={3} value={rules.lines} onChange={(lines) => set({ lines })} />
      <Slider label={t.rules.speed} min={8} max={30} value={rules.speed} onChange={(speed) => set({ speed })} />
      <Slider
        label={t.rules.shortest}
        min={400}
        max={3000}
        step={100}
        value={rules.shortest}
        format={seconds}
        onChange={(shortest) => set({ shortest })}
      />
      <Slider
        label={t.rules.longest}
        min={3000}
        max={12000}
        step={500}
        value={rules.longest}
        format={seconds}
        onChange={(longest) => set({ longest })}
      />
      <Slider
        label={t.rules.gap}
        min={0}
        max={400}
        step={20}
        value={rules.gap}
        format={(value) => fill(t.milliseconds, { count: value })}
        onChange={(gap) => set({ gap })}
      />
      {box("split")}
      {box("meaning", t.rules.meaningHint)}
      {box("pauses")}
      {box("overlaps")}
      <Button variant="strong" full busy={busy} onClick={save}>
        {t.apply}
      </Button>
      <p className="quiet text-small">{t.applyHint}</p>
    </Panel>
  );
}
