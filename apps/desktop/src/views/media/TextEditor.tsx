import {
  Chip,
  Button,
  Checkbox,
  ContextMenu,
  EmptyState,
  fill,
  IconButton,
  RowHead,
  RowList,
  Segmented,
  SegmentRow,
  Select,
  SplitPane,
  type MenuItem,
  type ReviewState,
  type SegmentRowProps,
} from "@cuebrook/ui";
import { useCallback, useEffect, useMemo, useRef, useState, type MouseEvent, type ReactNode } from "react";
import { Reading, Ready } from "../../App.tsx";
import { Rehear } from "../../dialogs/Rehear.tsx";
import { useKeyNames, useKeys, useSettings } from "../../lib/desk-settings.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { Change, LayerView, Segment, Speaker, TextLine, TextView } from "../../lib/library.ts";
import { setPicked } from "../../lib/picked.ts";
import { go, hrefOf } from "../../lib/router.ts";
import { onMac, useShortcuts } from "../../lib/shortcuts.ts";
import { speeds, useSound, useSpot, type Sound, type Spot } from "../../lib/sound.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { EditorTimeline } from "./EditorTimeline.tsx";
import { Film } from "./Film.tsx";
import { Rows } from "./Rows.tsx";
import { Side } from "./Side.tsx";
import { Writing } from "./Writing.tsx";

export const keyOf = (line: TextLine) => (line.source ?? line.segment)!.id + (line.source ? "" : " alone");
/** Where the times, the words and the speaker come from: what was said. */
export const baseOf = (line: TextLine): Segment => line.source ?? line.segment!;
export function stateOf(line: TextLine): ReviewState {
  if (!line.segment) return "pending";
  if (line.outdated) return "outdated";
  return line.segment.locked ? "approved" : line.segment.reviewed ? "reviewed" : "pending";
}
/** Below this the engine was not sure of the word. */
export const UNSURE = 0.8;
export const unsureIn = (one: Segment) => one.words.filter((word) => word.confidence < UNSURE).length;

/** Where a word begins in the text, in letters as the core counts them. */
export function letterOf(one: Segment, word: number): number | null {
  let from = 0;
  for (let at = 0; at <= word && at < one.words.length; at += 1) {
    const said = one.words[at].text.trim();
    const found = one.text.indexOf(said, from);
    if (found < 0) return null;
    if (at === word) return [...one.text.slice(0, found)].length;
    from = found + said.length;
  }
  return null;
}
const wordAt = (one: Segment, at: number) => one.words.reduce((found, word, i) => (word.from <= at ? i : found), 0);

/** The last line that has begun at this moment. */
function lineAt(lines: TextLine[], at: number): number {
  let [low, high] = [0, lines.length - 1];
  while (low < high) {
    const middle = (low + high + 1) >> 1;
    if (baseOf(lines[middle]).from <= at) low = middle;
    else high = middle - 1;
  }
  return low;
}

const everything = { speaker: "", language: "", state: "", unsure: false };

export function TextEditor({ layer, query, tools }: { layer: LayerView; query: URLSearchParams; tools: ReactNode }) {
  const { value: view, problem } = useRead(
    (library) => library.readLayer(layer.id),
    layer.id,
    "text",
    "passage",
    "library",
  );
  if (!view) return <Reading problem={problem} />;
  return <Editor layer={layer} view={view} query={query} tools={tools} />;
}

function Editor({
  layer,
  view,
  query,
  tools,
}: {
  layer: LayerView;
  view: TextView;
  query: URLSearchParams;
  tools: ReactNode;
}) {
  const text = useText();
  const t = text.translation;
  const e = text.editor;
  const words = useWords();
  const keyNames = useKeyNames();
  const { library, run } = useDesk();
  const { settings } = useSettings();
  const { media } = view.layer;
  const all = view.lines;
  const isTranslation = view.source !== null;
  const wanted = Number(query.get("at") ?? NaN);
  const [chosen, setChosen] = useState<string | null>(() =>
    all.length && Number.isFinite(wanted) ? keyOf(all[lineAt(all, wanted)]) : null,
  );
  const [picked, setPickedKeys] = useState<ReadonlySet<string>>(new Set());
  const [writing, setWriting] = useState<string | null>(null);
  const [word, setWord] = useState<{ key: string; at: number } | null>(null);
  const [only, setOnly] = useState(everything);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const [rehearing, setRehearing] = useState(false);
  const [tab, setTab] = useState("text");
  const cursor = useRef<number | null>(null);

  const speakers = useRead((library) => library.readSpeakers(media), `speakers ${media}`, "library", "text").value;
  const others = useRead((library) => library.otherLanguages(layer.id), `languages ${layer.id}`, "library").value;
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library").value;
  const tasks = useRead((library) => library.readTasks(), "tasks", "tasks").value;
  const again = tasks?.some(
    (task) => task.kind === "rehear" && task.layer === layer.id && ["waiting", "running"].includes(task.state),
  );
  const byId = useMemo(() => new Map(speakers?.map((one) => [one.id, one])), [speakers]);
  const languageOf = useMemo(() => new Map(others), [others]);

  const lines = useMemo(
    () =>
      all.filter((one) => {
        const base = baseOf(one);
        if (only.speaker && (base.speaker ?? "none") !== only.speaker) return false;
        if (only.language && (languageOf.get(base.id) ?? "main") !== only.language) return false;
        if (only.state && stateOf(one) !== only.state) return false;
        return !only.unsure || unsureIn(base) > 0;
      }),
    [all, only, languageOf],
  );
  const at = Math.max(
    0,
    lines.findIndex((line) => keyOf(line) === chosen),
  );
  const line = lines[at] as TextLine | undefined;
  const base = line && baseOf(line);

  const sound = useSound(media, Number.isFinite(wanted) ? wanted : (base?.from ?? 0));
  // Each change waits for the one before: what was typed is saved before the passage is cut.
  const turn = useRef<Promise<unknown>>(Promise.resolve());
  const change = useCallback(
    (what: Change) => (turn.current = turn.current.then(() => run(() => library.changeText(layer.id, what)))),
    [library, run, layer.id],
  );
  const undo = (redo: boolean) => (turn.current = turn.current.then(() => run(() => library.undoText(layer.id, redo))));

  const choose = (one: TextLine, play = settings.autoplay === "yes") => {
    const from = baseOf(one);
    setChosen(keyOf(one));
    if (writing && writing !== keyOf(one)) setWriting(null);
    if (play) sound.play(from.from, from.to);
    else sound.seek(from.from);
  };
  const move = (step: number) => {
    const next = lines[Math.min(lines.length - 1, Math.max(0, at + step))];
    if (next && next !== line) choose(next);
  };
  const press = (one: TextLine, event: MouseEvent) => {
    const key = keyOf(one);
    if (event.shiftKey || event.metaKey || event.ctrlKey) {
      const next = new Set(picked);
      if (event.shiftKey) {
        const to = lines.indexOf(one);
        for (const item of lines.slice(Math.min(at, to), Math.max(at, to) + 1)) next.add(keyOf(item));
        getSelection()?.removeAllRanges();
      } else if (!next.delete(key)) next.add(key);
      return setPickedKeys(next);
    }
    if (picked.size) setPickedKeys(new Set());
    if (key !== chosen) choose(one);
  };

  // While it plays, the passage of the moment is the chosen one.
  const spoken = useSpot(
    sound,
    useCallback(
      (spot: Spot) => {
        if (!spot.playing || !lines.length) return undefined;
        const one = lines[lineAt(lines, spot.at)];
        return baseOf(one).to >= spot.at ? keyOf(one) : undefined;
      },
      [lines],
    ),
  );
  useEffect(() => {
    if (spoken && !writing) setChosen(spoken);
    // Only another passage is a reason to follow. Someone who writes is not taken away.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [spoken]);

  /** The passages that an action is about: the ones that were picked, or the chosen one. */
  const about = picked.size ? all.filter((one) => picked.has(keyOf(one))) : line ? [line] : [];
  const ids = about.flatMap((one) => one.segment?.id ?? []);
  const wordNow = () =>
    word?.key === chosen && word && base?.words[word.at] ? word.at : base ? wordAt(base, sound.now().at) : 0;

  const leaveField = () => {
    if (writing) (document.activeElement as HTMLElement | null)?.blur();
  };
  const split = () => {
    if (!line?.segment || isTranslation) return;
    const place = writing ? cursor.current : letterOf(line.segment, wordNow());
    if (!place) return;
    leaveField();
    setWriting(null);
    void change({ what: "split", id: line.segment.id, at: place });
  };
  const canJoin = !isTranslation && (picked.size > 1 || (!!line && all.indexOf(line) < all.length - 1));
  const join = () => {
    if (!line?.segment || !canJoin) return;
    leaveField();
    const first = all.indexOf(line);
    const both = picked.size > 1 ? about : all.slice(first, first + 2);
    setPickedKeys(new Set());
    setChosen(keyOf(both[0]));
    void change({ what: "join", ids: both.map((one) => one.segment!.id) });
  };
  const mark = (state: "pending" | "reviewed" | "approved") =>
    change({ what: "mark", ids, reviewed: state !== "pending", locked: state === "approved" });
  const approve = () => {
    if (!ids.length) return;
    leaveField();
    void mark("approved");
    if (!picked.size) move(1);
    setPickedKeys(new Set());
  };
  const speak = (id: string | null) => {
    if (!isTranslation && ids.length) void change({ what: "speaker", ids, speaker: id });
  };
  const nextUnsure = () => {
    for (let step = 0; step <= lines.length; step += 1) {
      const one = lines[(at + step) % lines.length];
      if (!one) return;
      const from = step === 0 && word?.key === keyOf(one) ? word.at + 1 : 0;
      const found = baseOf(one).words.findIndex((item, i) => i >= from && item.confidence < UNSURE);
      if (found < 0) continue;
      setChosen(keyOf(one));
      setWord({ key: keyOf(one), at: found });
      const item = baseOf(one).words[found];
      return sound.play(Math.max(baseOf(one).from, item.from - 600), Math.min(baseOf(one).to, item.to + 600));
    }
  };
  const time = (edge: "from" | "to") => {
    if (!line?.segment || isTranslation) return;
    const place = Math.round(sound.now().at);
    const [from, to] = edge === "from" ? [place, line.segment.to] : [line.segment.from, place];
    if (from < to) void change({ what: "time", id: line.segment.id, from, to });
  };
  const copy = () =>
    run(() => navigator.clipboard.writeText(about.map((one) => (one.segment ?? one.source)!.text).join("\n")));
  const exportPicked = () => {
    setPicked(layer.id, picked.size ? ids : []);
    go({ page: "media", media, step: "export" });
  };
  const faster = (step: number) => {
    const now = speeds.indexOf(sound.speed);
    sound.setSpeed(speeds[Math.min(speeds.length - 1, Math.max(0, now + step))]);
  };
  const openFind = () => go({ page: "media", media, step: "find" }, { layer: layer.id });

  useShortcuts(useKeys(), {
    playPause: () => sound.toggle(),
    back: () => sound.seek(sound.now().at - 2_000),
    repeat: () => base && sound.play(base.from, base.to),
    slower: () => faster(-1),
    faster: () => faster(1),
    next: () => move(1),
    previous: () => move(-1),
    uncertain: nextUnsure,
    approve,
    pending: () => void (ids.length && mark("pending")),
    speaker: (event) => {
      const one = speakers?.[Number(event.code.slice(-1)) - 1];
      if (one) speak(one.id);
    },
    split,
    join,
    start: () => time("from"),
    end: () => time("to"),
    rehear: () => !isTranslation && ids.length && setRehearing(true),
    undo: () => void undo(false),
    redo: () => void undo(true),
    find: openFind,
    export: exportPicked,
    copy: () => void copy(),
  });
  // The keys that belong to a list: they change nothing, so they need no combination.
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
      if (target.closest("input, textarea, select, dialog, [role=slider], [role=menu], [role=separator]")) return;
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        const step = event.key === "ArrowDown" ? 1 : -1;
        const next = lines[at + step];
        if (event.shiftKey && line && next) {
          setPickedKeys(new Set([...picked, keyOf(line), keyOf(next)]));
          setChosen(keyOf(next));
        } else move(step);
      }
      if (event.key === "Escape" && picked.size) setPickedKeys(new Set());
      if (event.key === "Enter" && line && !target.closest("button, a")) {
        event.preventDefault();
        setChosen(keyOf(line));
        setWriting(keyOf(line));
      }
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  });

  const reviewed = all.filter((one) => one.segment?.reviewed && !one.outdated).length;
  const outdated = all.filter((one) => one.outdated).length;
  const unsure = useMemo(() => lines.reduce((sum, one) => sum + unsureIn(baseOf(one)), 0), [lines]);
  const found = [...new Set(others?.map(([, language]) => language))];
  const canWrite = (one: TextLine | undefined) => !!one && !one.segment?.locked;
  const save = (one: TextLine, said: string) => {
    if (one.segment) return void change({ what: "write", id: one.segment.id, text: said });
    const source = one.source!;
    void change({ what: "insert", from: source.from, to: source.to, text: said, source: source.id });
  };
  const items: MenuItem[] = [
    { id: "play", label: e.play, icon: "play", keys: keyNames("repeat") },
    { id: "write", label: e.write, icon: "edit", disabled: !canWrite(line) },
    { id: "approve", label: e.approve, icon: "check", keys: keyNames("approve"), disabled: !ids.length },
    ...(isTranslation
      ? []
      : ([
          { id: "split", label: e.split, icon: "cut", keys: keyNames("split"), disabled: !canWrite(line) },
          { id: "join", label: e.join, icon: "join", keys: keyNames("join"), disabled: !canJoin },
          { id: "rehear", label: e.rehear, icon: "spark", keys: keyNames("rehear"), disabled: !canWrite(line) },
        ] satisfies MenuItem[])),
    { id: "favorite", label: line?.segment?.favorite ? e.unfavorite : e.favorite, icon: "star", disabled: !ids.length },
    { id: "copy", label: e.copy, icon: "copy", keys: keyNames("copy") },
    { id: "remove", label: e.remove, icon: "trash", danger: true, disabled: !ids.length || !canWrite(line) },
  ];
  const pick = (id: string) => {
    if (id === "play" && base) sound.play(base.from, base.to);
    if (id === "write" && line) setWriting(keyOf(line));
    if (id === "approve") approve();
    if (id === "split") split();
    if (id === "join") join();
    if (id === "rehear") setRehearing(true);
    if (id === "favorite") void change({ what: "mark", ids, favorite: !line?.segment?.favorite });
    if (id === "copy") void copy();
    if (id === "remove") {
      setPickedKeys(new Set());
      void change({ what: "remove", ids });
    }
  };

  const cues = (of: (one: TextLine) => Segment | null) =>
    all.flatMap((one) => {
      const item = of(one);
      return item ? [{ id: keyOf(one), start: baseOf(one).from, end: baseOf(one).to, label: item.text }] : [];
    });
  const code = (language: string) => language.toUpperCase();
  const status = [
    isTranslation || all.length === lines.length
      ? fill(t.progress, { reviewed, total: all.length })
      : words.count(lines.length, e.passages),
    unsure > 0 && `${words.count(unsure, e.unsure)}.`,
    picked.size > 0 && words.count(picked.size, e.picked),
    outdated > 0 && fill(t.outdatedCount, { count: outdated }),
    layer.state === "running" && isTranslation && t.running,
    layer.state === "waiting" && isTranslation && t.waiting,
    again && e.rehearing,
  ].filter(Boolean);
  const hasFilter = JSON.stringify(only) !== JSON.stringify(everything);
  return (
    <div className="editor" data-tab={tab}>
      <h1 className="cb-hidden">{`${view.mediaName}, ${isTranslation ? text.steps.translation : text.steps.transcript}`}</h1>
      <div className="text-tools">
        <IconButton
          icon="undo"
          label={`${t.undo}, ${keyNames("undo")}`}
          disabled={!view.undo}
          onClick={() => undo(false)}
        />
        <IconButton
          icon="redo"
          label={`${t.redo}, ${keyNames("redo")}`}
          disabled={!view.redo}
          onClick={() => undo(true)}
        />
        {!isTranslation && (
          <>
            <Button icon="cut" title={e.splitHint} disabled={!canWrite(line)} onClick={split}>
              {e.split}
            </Button>
            <Button icon="join" disabled={!canJoin || !canWrite(line)} onClick={join}>
              {e.join}
            </Button>
            <Button icon="spark" disabled={!canWrite(line) || again} onClick={() => setRehearing(true)}>
              {e.rehear}
            </Button>
            <Button icon="search" onClick={openFind}>
              {e.find}
            </Button>
          </>
        )}
        {tools}
        <span className="end cb-row">
          <span className="quiet text-small">
            {fill(e.reviewed, { percent: words.number(all.length ? Math.floor((reviewed * 100) / all.length) : 0) })}
          </span>
          {!isTranslation && (
            <Button icon="book" href={hrefOf({ page: "media", media, step: "results" })}>
              {text.results.compare}
            </Button>
          )}
          <Button icon="clock" href={hrefOf({ page: "media", media, step: "changes" }, { layer: layer.id })}>
            {e.history}
          </Button>
          <Button icon="up" onClick={exportPicked}>
            {picked.size ? e.exportPicked : text.steps.export}
          </Button>
        </span>
      </div>
      <SplitPane
        sideLabel={e.details}
        side={
          line && (
            <>
              {file?.probe.video && <Film media={file} sound={sound} />}
              <Side
                key={keyOf(line)}
                line={line}
                number={all.indexOf(line) + 1}
                view={view}
                layer={layer}
                sound={sound}
                speakers={speakers ?? []}
                language={languageOf.get(baseOf(line).id)}
                busy={!!again}
                onWrite={() => setWriting(keyOf(line))}
                onChange={change}
                onState={mark}
                onNext={() => move(1)}
                onSpeaker={speak}
              />
            </>
          )
        }
      >
        <div className="editor-tabs">
          <Segmented
            label={e.show}
            value={tab}
            onChange={setTab}
            options={[
              { value: "text", label: e.text },
              { value: "details", label: e.details },
            ]}
          />
        </div>
        <div className="table-box" data-scroll>
          <div className="tools filters">
            <Select
              label={e.speaker}
              hideLabel
              value={only.speaker}
              onChange={(event) => setOnly({ ...only, speaker: event.target.value })}
              options={[
                { value: "", label: e.allSpeakers },
                ...(speakers ?? []).map((one) => ({ value: one.id, label: one.name })),
                { value: "none", label: e.noSpeaker },
              ]}
            />
            {found.length > 0 && (
              <Select
                label={e.language}
                hideLabel
                value={only.language}
                onChange={(event) => setOnly({ ...only, language: event.target.value })}
                options={[
                  { value: "", label: e.allLanguages },
                  { value: "main", label: words.language((view.source ?? view.layer).language) },
                  ...found.map((one) => ({ value: one, label: words.language(one) })),
                ]}
              />
            )}
            <Select
              label={e.state}
              hideLabel
              value={only.state}
              onChange={(event) => setOnly({ ...only, state: event.target.value })}
              options={[
                { value: "", label: e.allStates },
                ...(["pending", "reviewed", "approved"] as const).map((one) => ({ value: one, label: e.states[one] })),
                ...(isTranslation ? [{ value: "outdated", label: text.languages.outdated }] : []),
              ]}
            />
            <Checkbox label={e.onlyUnsure} checked={only.unsure} onChange={(unsure) => setOnly({ ...only, unsure })} />
            <span role="status" className="quiet text-small end">
              {status.join(" ")}
            </span>
          </div>
          {lines.length ? (
            <RowList label={t.rows}>
              {isTranslation && (
                <RowHead
                  labels={[
                    e.time,
                    e.speaker,
                    fill(e.originalOf, { language: words.language(view.source!.language) }),
                    words.language(view.layer.language),
                    e.state,
                  ]}
                />
              )}
              <Rows items={lines} keyOf={keyOf} active={chosen ?? undefined}>
                {(one) => {
                  const key = keyOf(one);
                  const from = baseOf(one);
                  const speaker = from.speaker ? byId.get(from.speaker) : undefined;
                  const field = writing === key && (
                    <Writing
                      label={isTranslation ? t.translated : t.said}
                      text={one.segment?.text ?? ""}
                      lang={view.layer.language}
                      onSave={(said) => save(one, said)}
                      onLeave={() => setWriting(null)}
                      onPlace={(place) =>
                        (cursor.current = [
                          ...(document.activeElement as HTMLTextAreaElement).value.slice(0, place),
                        ].length)
                      }
                    />
                  );
                  return (
                    <Passage
                      sound={sound}
                      segment={from}
                      speaker={speaker?.name.split(" ")[0] ?? ""}
                      tone={speaker?.tone ?? 1}
                      lang={from.language ?? view.source?.language ?? view.layer.language}
                      extra={from.language ? <Chip>{words.language(from.language)}</Chip> : undefined}
                      translationLang={view.layer.language}
                      state={stateOf(one)}
                      selected={line === one}
                      picked={picked.has(key)}
                      editing={(!isTranslation && field) || undefined}
                      translation={isTranslation ? field || (one.segment?.text ?? "") : undefined}
                      onSelect={(event) => press(one, event)}
                      onWord={(start, index) => {
                        if (writing === key) return;
                        setChosen(key);
                        setWord({ key, at: index });
                        sound.play(start, sound.now().playing ? null : from.to);
                      }}
                      onWrite={() => {
                        if (!canWrite(one)) return;
                        setChosen(key);
                        setWriting(key);
                      }}
                      onMenu={(place) => {
                        if (!picked.has(key)) setPickedKeys(new Set());
                        if (key !== chosen) setChosen(key);
                        setMenu(place);
                      }}
                    />
                  );
                }}
              </Rows>
            </RowList>
          ) : (
            <EmptyState
              title={hasFilter ? e.nothing : t.noText}
              actions={hasFilter && <Button onClick={() => setOnly(everything)}>{e.clear}</Button>}
            >
              {hasFilter ? e.nothingBody : t.noTextBody}
            </EmptyState>
          )}
        </div>
      </SplitPane>
      <EditorTimeline
        sound={sound}
        duration={view.duration}
        onStep={move}
        onPick={(track, id) => {
          if (track === "words" && line) {
            const item = baseOf(line).words[Number(id)];
            setWord({ key: keyOf(line), at: Number(id) });
            return sound.play(item.from, item.to);
          }
          const one = all.find((item) => keyOf(item) === id);
          if (one) choose(one);
        }}
        tracks={
          isTranslation
            ? [
                {
                  id: "source",
                  label: code(view.source!.language),
                  cues: cues((one) => one.source),
                  tone: 1,
                  active: line && keyOf(line),
                },
                {
                  id: "translation",
                  label: code(view.layer.language),
                  cues: cues((one) => one.segment),
                  tone: 2,
                  active: line && keyOf(line),
                },
              ]
            : [
                {
                  id: "passages",
                  label: t.rows,
                  cues: cues((one) => one.segment),
                  tone: 2,
                  active: line && keyOf(line),
                },
                {
                  id: "words",
                  label: e.words,
                  tone: 2,
                  active: word?.key === chosen ? String(word?.at) : undefined,
                  cues: (base?.words ?? []).map((item, i) => ({
                    id: String(i),
                    start: item.from,
                    end: item.to,
                    label: item.text.trim(),
                  })),
                },
              ]
        }
        end={
          <Button className="only-narrow" variant="primary" onClick={approve}>
            {e.approve}
          </Button>
        }
      />
      <ContextMenu
        at={menu}
        label={e.passages.one.replace("{count}", String(all.indexOf(line!) + 1))}
        items={items}
        onPick={pick}
        onClose={() => setMenu(null)}
      />
      {rehearing && <Rehear layer={view.layer} ids={ids} onClose={() => setRehearing(false)} />}
      <Ready />
    </div>
  );
}

type PassageProps = Omit<SegmentRowProps, "start" | "words" | "position"> & { sound: Sound; segment: Segment };
/** A row that knows which of its words is being said. Only the chosen one listens. */
function Passage({ sound, segment, ...rest }: PassageProps) {
  const { selected } = rest;
  const position = useSpot(
    sound,
    useCallback(
      (spot: Spot) => {
        if (!selected || spot.at < segment.from || spot.at > segment.to) return undefined;
        return segment.words[wordAt(segment, spot.at)]?.from;
      },
      [selected, segment],
    ),
  );
  return (
    <SegmentRow
      {...rest}
      start={segment.from}
      position={position}
      words={
        segment.words.length
          ? segment.words.map((word) => ({ text: word.text.trim(), start: word.from, confidence: word.confidence }))
          : [{ text: segment.text, start: segment.from }]
      }
    />
  );
}

export type { Speaker };
export const pickKey = onMac ? "⌘" : "Ctrl";
