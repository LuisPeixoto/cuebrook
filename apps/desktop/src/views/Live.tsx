import {
  Button,
  Checkbox,
  fill,
  formatTime,
  KeyValues,
  LevelMeter,
  LiveRow,
  Notice,
  PageHeader,
  Panel,
  PrivacyBadge,
  RadioCards,
  RecordingBar,
  Segmented,
  Select,
  Slider,
  TextField,
} from "@cuebrook/ui";
import { useEffect, useMemo, useRef, useState } from "react";
import { Reading, Ready, sentenceOf } from "../App.tsx";
import { ClosingDialog } from "../dialogs/ClosingDialog.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Glossary, SoundFrom, Wanted } from "../lib/library.ts";
import { levelOf, personOf, useRecording, type Session } from "../lib/recording.ts";
import { go } from "../lib/router.ts";
import type { Settings } from "../lib/settings.ts";
import { useDesk, useLibraryEvent, useRead } from "../lib/use-library.tsx";
import { languageCodes, useWords } from "../lib/words.ts";
import { LeftRecordings, Marks, NoProject, plain, useDevices, useModelFor, Discard } from "./Record.tsx";

export function Live({ settings }: { settings: Settings }) {
  const session = useRecording();
  const library = useRead((library) => library.read(), "library");
  if (session === undefined || !library.value) return <Reading problem={library.problem} />;
  const projects = library.value.projects.filter((one) => one.shelf.shelf === "active");
  return (
    <>
      {session ? <Now session={session} /> : <Setup projects={projects} settings={settings} />}
      <Ready />
    </>
  );
}

/** How much has to be new before the sentence is heard again, in milliseconds. */
const paces = { fast: 1000, balanced: 3000, careful: 6000 } as const;
type Pace = keyof typeof paces;

function Setup({ projects, settings }: { projects: { id: string; name: string }[]; settings: Settings }) {
  const text = useText();
  const t = text.live;
  const words = useWords();
  const { library, run } = useDesk();
  const { models, installed, model: best } = useModelFor(settings);
  const microphones = useDevices("microphone");
  const computers = useDevices("computer");
  const glossaries = useRead((library) => library.readGlossaries(), "glossaries", "library").value;
  const health = useRead((library) => library.readModels(), "models", "models").value;
  const [on, setOn] = useState({ microphone: true, computer: false, second: false });
  const [ids, setIds] = useState<Record<string, string>>({});
  const [spoken, setSpoken] = useState("");
  const [to, setTo] = useState("");
  const [interval, setInterval_] = useState<number>(paces.balanced);
  const [picked, setPicked] = useState<string | null>(null);
  const [people, setPeople] = useState(true);
  const [title, setTitle] = useState("");
  const [project, setProject] = useState(settings.lastProject ?? "");
  const [glossary, setGlossary] = useState("");
  const [floating, setFloating] = useState(false);
  const [again, setAgain] = useState(true);
  const [agreed, setAgreed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [testing, setTesting] = useState(false);
  const levels = useRead((library) => library.readLevels(), "levels", "recording").value ?? [];
  const place = projects.some((one) => one.id === project) ? project : (projects[0]?.id ?? "");
  // Live, a small model that keeps up is worth more than a good one that is late.
  const quick = [...installed].filter((one) => one.accuracy <= 3).at(-1)?.id;
  const model = picked ?? quick ?? best ?? "";
  const ears = models?.models.some((one) => one.kind === "voices" && one.state === "installed");
  const translators = models?.models.filter((one) => one.kind === "translation" && one.state === "installed") ?? [];
  const translator = translators.find((one) => one.id === models?.suggestedTranslator) ?? translators[0];
  const second = microphones.options.filter((one) => one.value !== (ids.microphone ?? microphones.default));
  const sources = useMemo(() => {
    const list: Wanted[] = [];
    const add = (from: SoundFrom, id: string | undefined) => id && list.push({ id, from, gain: 0 });
    if (on.microphone) add("microphone", ids.microphone ?? microphones.default);
    if (on.computer) add("computer", ids.computer ?? computers.default);
    if (on.second) add("microphone", ids.second ?? second[0]?.value);
    return list;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [on, ids, microphones.default, computers.default, second[0]?.value]);
  // What is being tried changes with the choices, and stops when the screen is left.
  useEffect(() => {
    if (testing) void run(() => library.trySources(sources));
  }, [testing, sources, library, run]);
  useEffect(() => () => void library.trySources([]).catch(() => {}), [library]);
  const pace = (Object.keys(paces) as Pace[]).find((one) => paces[one] === interval) ?? "";
  if (!projects.length) return <NoProject title={t.title} />;
  const chosen = glossaries?.find((one) => one.id === glossary);
  const card = (
    key: "microphone" | "computer" | "second",
    options: { value: string; label: string }[],
    label: string,
  ) => {
    const order = (["microphone", "computer", "second"] as const).filter((one) => on[one]).indexOf(key);
    return (
      <div className="source">
        <Checkbox
          label={label}
          checked={on[key]}
          disabled={!options.length}
          onChange={(value) => setOn({ ...on, [key]: value })}
        />
        <Select
          label={label}
          hideLabel
          disabled={!on[key]}
          value={
            ids[key] ??
            (key === "computer" ? computers.default : key === "second" ? second[0]?.value : microphones.default) ??
            ""
          }
          onChange={(event) => setIds({ ...ids, [key]: event.target.value })}
          options={options.length ? options : [{ value: "", label: t.none }]}
        />
        {on[key] && testing ? (
          <LevelMeter label={t.signal} value={levelOf(levels[order])} />
        ) : (
          <p className="quiet text-small">
            {!options.length ? (key === "computer" ? t.noComputer : t.none) : on[key] ? t.notTested : t.off}
          </p>
        )}
      </div>
    );
  };
  const start = async () => {
    setBusy(true);
    const now = Date.now();
    const started = await run(async () => {
      await library.startRecording({
        title: title.trim() || fill(t.untitled, { when: `${words.date(now)} ${words.clock(now)}` }),
        project: place,
        sources,
        stereo: false,
        fine: false,
        pauseAfter: null,
        live: {
          model,
          language: spoken || null,
          prompt: termsOf(chosen),
          interval,
          to: to && translator ? to : null,
          translator: to && translator ? translator.id : null,
          people: people && !!ears,
        },
        after: again && best ? { ...plain(best), language: spoken || null, prompt: termsOf(chosen) } : null,
        clean: false,
        names: t.names,
      });
      if (floating) await library.openCaptions(t.window);
      return true;
    });
    if (!started) setBusy(false);
  };
  return (
    <>
      <LeftRecordings projects={projects} />
      <PageHeader title={t.title} description={t.description} />
      <div className="with-side">
        <div className="stack">
          <Panel
            title={t.where}
            actions={
              <Button
                icon="mic"
                disabled={!sources.length}
                onClick={() => {
                  if (testing) void library.trySources([]).catch(() => {});
                  setTesting(!testing);
                }}
              >
                {testing ? t.stopTest : t.test}
              </Button>
            }
          >
            <div className="tiles">
              {card("microphone", microphones.options, t.microphone)}
              {card("computer", computers.options, t.computer)}
              {card("second", second, t.second)}
            </div>
            <p className="quiet text-small">{t.apart}</p>
          </Panel>
          <Panel title={t.languages}>
            <div className="tiles">
              <Select
                label={t.spoken}
                value={spoken}
                onChange={(event) => setSpoken(event.target.value)}
                options={[
                  { value: "", label: text.transcribe.detect },
                  ...[...new Set(languageCodes.map((code) => code.split("-")[0]))].map((code) => ({
                    value: code,
                    label: words.language(code),
                  })),
                ]}
              />
              <Select
                label={t.translateTo}
                value={to}
                disabled={!translator}
                hint={translator ? undefined : t.noTranslator}
                onChange={(event) => setTo(event.target.value)}
                options={[
                  { value: "", label: t.noTranslation },
                  ...languageCodes.map((code) => ({ value: code, label: words.language(code) })),
                ]}
              />
            </div>
          </Panel>
          <Panel title={t.speed}>
            <RadioCards
              label={t.speed}
              hideLabel
              columns={2}
              value={pace}
              onChange={(value) => setInterval_(paces[value as Pace])}
              options={(Object.keys(paces) as Pace[]).map((one) => ({
                value: one,
                label: t.paces[one],
                hint: t.paceHints[one],
              }))}
            />
            <Slider
              label={t.interval}
              min={0.5}
              max={10}
              step={0.5}
              value={interval / 1000}
              format={(value) => fill(text.audio.seconds, { count: words.number(value, 1) })}
              onChange={(value) => setInterval_(value * 1000)}
            />
            <Select
              label={t.model}
              hint={t.modelHint}
              value={model}
              onChange={(event) => setPicked(event.target.value)}
              options={installed.map((one) => ({ value: one.id, label: one.name }))}
            />
            <Checkbox
              label={t.people}
              hint={ears ? t.peopleHint : t.peopleMissing}
              checked={people && !!ears}
              disabled={!ears}
              onChange={setPeople}
            />
          </Panel>
        </div>
        <div className="stack">
          <Panel title={t.session}>
            <TextField
              label={t.name}
              value={title}
              maxLength={120}
              placeholder={t.namePlaceholder}
              onChange={(event) => setTitle(event.target.value)}
            />
            <Select
              label={text.record.project}
              value={place}
              onChange={(event) => setProject(event.target.value)}
              options={projects.map((one) => ({ value: one.id, label: one.name }))}
            />
            {!!glossaries?.length && (
              <Select
                label={t.glossary}
                value={glossary}
                onChange={(event) => setGlossary(event.target.value)}
                options={[
                  { value: "", label: t.noGlossary },
                  ...glossaries.map((one) => ({ value: one.id, label: one.name })),
                ]}
              />
            )}
            <Checkbox label={t.openWindow} checked={floating} onChange={setFloating} />
            <Checkbox
              label={t.again}
              hint={best ? nameOf(installed, best) : undefined}
              checked={again && !!best}
              disabled={!best}
              onChange={setAgain}
            />
          </Panel>
          <Panel title={t.before}>
            <Checkbox label={t.agreed} checked={agreed} onChange={setAgreed} />
            <p className="quiet text-small">{t.agreedHint}</p>
          </Panel>
          <Panel title={t.readyFor}>
            <KeyValues
              items={[
                { label: t.disk, value: words.duration(((health?.free ?? 0) / 96_000 / (sources.length || 1)) * 1000) },
              ]}
            />
            {!installed.length && <Notice tone="info" title={text.transcribe.noModels} />}
            <Button
              variant="primary"
              icon="mic"
              full
              busy={busy}
              disabled={!sources.length || !agreed || !model}
              onClick={() => void start()}
            >
              {t.start}
            </Button>
            <PrivacyBadge />
          </Panel>
        </div>
      </div>
    </>
  );
}

const nameOf = (list: { id: string; name: string }[], id: string) => list.find((one) => one.id === id)?.name;
/** The names that the model should expect. More than this does not fit in what it reads before the sound. */
const termsOf = (glossary: Glossary | undefined) =>
  glossary?.terms
    .map((term) => term.text)
    .slice(0, 60)
    .join(", ")
    .slice(0, 600) ?? "";

type Shown = "both" | "original" | "translation";

function Now({ session }: { session: NonNullable<Session> }) {
  const text = useText();
  const t = text.live;
  const words = useWords();
  const { library, run } = useDesk();
  const [shown, setShown] = useState<Shown>("both");
  const [copied, setCopied] = useState(false);
  const [busy, setBusy] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const { beat, all, now, live } = session;
  const translated = !!live?.to;
  const view = translated ? shown : "original";
  const list = useRef<HTMLDivElement>(null);
  const follows = useRef(true);
  // It goes with what is said, unless a person went back to read.
  useEffect(() => {
    const box = list.current;
    if (box && follows.current) box.scrollTop = box.scrollHeight;
  });
  const finish = async () => {
    setBusy(true);
    const media = await run(() => library.finishRecording());
    setBusy(false);
    if (media) go(live ? { page: "live-end", media } : { page: "media", media, step: "audio" });
  };
  const copy = async () => {
    const said = all.map((line) =>
      [
        `[${formatTime(line.from)}] ${personOf(t.names.person, line.who) ?? ""}`.trim(),
        view !== "translation" && line.text.trim(),
        view !== "original" && line.translation?.trim(),
      ]
        .filter(Boolean)
        .join("\n"),
    );
    await navigator.clipboard.writeText(said.join("\n\n"));
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };
  const row = (line: (typeof all)[number], pending: boolean) => (
    <LiveRow
      key={pending ? "now" : line.from}
      time={line.from}
      speaker={personOf(t.names.person, line.who)}
      tone={(((line.who ?? 0) % 6) + 1) as 1}
      text={view === "translation" && line.translation ? undefined : line.text.trim()}
      translation={view === "original" ? undefined : (line.translation?.trim() ?? undefined)}
      pending={pending}
    />
  );
  const names = session.sources.map((from) => (from === "microphone" ? t.microphone : t.computer));
  return (
    <>
      <h1 className="cb-hidden">{session.title}</h1>
      <RecordingBar
        label={beat.waiting ? text.record.waiting : beat.paused ? text.record.paused : text.record.recording}
        time={beat.at}
        title={session.title}
        hint={beat.failed ? undefined : t.saved}
        paused={beat.paused}
      />
      {beat.failed && <Notice tone="negative" title={text.record.failed} />}
      {beat.lost.length > 0 && <Notice tone="warning" title={text.record.lost} />}
      {session.textProblem && (
        <Notice tone="warning" title={t.textStopped}>
          {sentenceOf(session.textProblem, text.failures)} {t.textStoppedBody}
        </Notice>
      )}
      <div className="with-side">
        <Panel
          title={t.text}
          actions={
            <>
              {translated && (
                <Segmented
                  label={t.show}
                  value={shown}
                  onChange={(value) => setShown(value as Shown)}
                  options={(["both", "original", "translation"] as const).map((value) => ({
                    value,
                    label: t.shows[value],
                  }))}
                />
              )}
              <Button icon="copy" disabled={!all.length} onClick={() => void copy()}>
                {copied ? t.copied : t.copy}
              </Button>
            </>
          }
        >
          <div
            ref={list}
            className="live-text"
            tabIndex={0}
            role="log"
            aria-label={t.text}
            onScroll={(event) => {
              const box = event.currentTarget;
              follows.current = box.scrollHeight - box.scrollTop - box.clientHeight < 80;
            }}
          >
            {all.map((line) => row(line, false))}
            {now && row(now, true)}
            {!all.length && !now && <p className="quiet">{t.listening}</p>}
          </div>
        </Panel>
        <div className="stack">
          <Panel title={t.sound}>
            {beat.levels.map((levels, at) => (
              <LevelMeter key={at} label={names[at]} value={levelOf(levels)} />
            ))}
            <KeyValues
              items={[
                { label: t.found, value: session.language ? words.language(session.language) : "…" },
                ...(session.behind > 4000 ? [{ label: t.behind, value: words.duration(session.behind) }] : []),
              ]}
            />
            {session.behind > 15_000 && <p className="quiet text-small">{t.behindHint}</p>}
          </Panel>
          <Panel title={t.controls}>
            <Button icon="captions" full onClick={() => run(() => library.openCaptions(t.window))}>
              {t.openWindow}
            </Button>
            <Button icon="pin" full onClick={() => run(() => library.markRecording(null, ""))}>
              {text.record.mark}
            </Button>
            <div className="pair">
              <Button icon="pause" onClick={() => run(() => library.pauseRecording(!beat.paused))}>
                {beat.paused ? text.record.goOn : text.record.pause}
              </Button>
              <Button variant="primary" icon="stop" busy={busy} onClick={() => void finish()}>
                {t.end}
              </Button>
            </div>
            <Button variant="quiet" onClick={() => setLeaving(true)}>
              {text.record.discard}
            </Button>
          </Panel>
          <Panel title={text.record.marks}>
            <Marks marks={session.marks} />
          </Panel>
          <Panel title={t.others}>
            <p>{t.othersBody}</p>
          </Panel>
        </div>
      </div>
      {leaving && <Discard onClose={() => setLeaving(false)} />}
    </>
  );
}

/** Closing the window would end the recording, so it is asked before. */
export function Closing() {
  const [asked, setAsked] = useState(false);
  useLibraryEvent((event) => event.kind === "closing" && setAsked(true));
  return asked ? <ClosingDialog onClose={() => setAsked(false)} /> : null;
}
