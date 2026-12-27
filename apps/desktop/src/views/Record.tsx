import {
  Button,
  Checkbox,
  DataTable,
  Dialog,
  EmptyState,
  fill,
  formatTime,
  LevelMeter,
  Notice,
  PageHeader,
  Panel,
  Select,
  Slider,
  TextField,
  Toggle,
  Waveform,
} from "@cuebrook/ui";
import { useEffect, useRef, useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { LeftRecording, SoundDevice, TranscribeOptions, Wanted } from "../lib/library.ts";
import { levelOf, useRecording } from "../lib/recording.ts";
import { go, hrefOf } from "../lib/router.ts";
import type { Settings } from "../lib/settings.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

const BARS = 160;

/** What to transcribe with by default: the model that a person uses, or the best one that is here. */
export function useModelFor(settings: Settings) {
  const models = useRead((library) => library.readModels(), "models", "models").value;
  const installed = models?.models.filter((one) => one.kind === "speech" && one.state === "installed") ?? [];
  const chosen = [settings.model, models?.suggested].find((id) => installed.some((one) => one.id === id));
  return { models, installed, model: chosen ?? installed[0]?.id };
}
export const plain = (model: string): TranscribeOptions => ({
  model,
  service: null,
  language: null,
  prompt: "",
  beam: 5,
  captions: null,
  voices: null,
});

/** How the devices are called: the system knows the microphones, and the sound of the computer has a name of ours. */
export function useDevices(from: SoundDevice["from"]) {
  const text = useText();
  const all = useRead((library) => library.readDevices(), "devices", "recording").value;
  const mine = all?.filter((one) => one.from === from) ?? [];
  return {
    ready: !!all,
    options: mine.map((one) => ({ value: one.id, label: one.name || text.record.allApps })),
    default: (mine.find((one) => one.default) ?? mine[0])?.id,
  };
}

export function Record({ settings }: { settings: Settings }) {
  const text = useText();
  const session = useRecording();
  const library = useRead((library) => library.read(), "library");
  if (session === undefined || !library.value) return <Reading problem={library.problem} />;
  const projects = library.value.projects.filter((one) => one.shelf.shelf === "active");
  if (session?.live) {
    return (
      <EmptyState
        title={text.live.running}
        actions={
          <Button variant="primary" href={hrefOf({ page: "live" })}>
            {text.live.back}
          </Button>
        }
      >
        {session.title}
      </EmptyState>
    );
  }
  return (
    <>
      <LeftRecordings projects={projects} />
      <Desk session={session} projects={projects} settings={settings} />
      <Ready />
    </>
  );
}

function Desk(props: {
  session: ReturnType<typeof useRecording>;
  projects: { id: string; name: string }[];
  settings: Settings;
}) {
  const { session, projects, settings } = props;
  const text = useText();
  const t = text.record;
  const { library, run } = useDesk();
  const words = useWords();
  const microphones = useDevices("microphone");
  const { model } = useModelFor(settings);
  const [title, setTitle] = useState("");
  const [picked, setPicked] = useState<string | null>(null);
  const [project, setProject] = useState(settings.lastProject ?? "");
  const [fine, setFine] = useState(true);
  const [stereo, setStereo] = useState(false);
  const [gain, setGain] = useState(0);
  const [warn, setWarn] = useState(true);
  const [transcribe, setTranscribe] = useState(true);
  const [clean, setClean] = useState(false);
  const [pauses, setPauses] = useState(false);
  const [busy, setBusy] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const device = picked ?? microphones.default ?? "";
  const place = projects.some((one) => one.id === project) ? project : (projects[0]?.id ?? "");
  const wave = useWave(session?.beat.at ?? 0, levelOf(session?.beat.levels[0]));
  const levels = session?.beat.levels[0];
  const hot = warn && levels?.some((one) => one > -1);

  const start = async () => {
    setBusy(true);
    const source: Wanted = { id: device, from: "microphone", gain };
    const now = new Date();
    await run(() =>
      library.startRecording({
        title: title.trim() || fill(t.untitled, { when: `${words.date(now.getTime())} ${words.clock(now.getTime())}` }),
        project: place,
        sources: [source],
        stereo,
        fine,
        pauseAfter: pauses ? 30_000 : null,
        live: null,
        after: transcribe && model ? plain(model) : null,
        clean,
        names: text.live.names,
      }),
    );
    setBusy(false);
  };
  const finish = async () => {
    setBusy(true);
    const media = await run(() => library.finishRecording());
    setBusy(false);
    if (media) go({ page: "media", media, step: "audio" });
  };
  if (!projects.length) return <NoProject title={t.title} />;
  return (
    <>
      <PageHeader title={t.title} description={t.description} />
      <div className="with-side">
        <div className="stack">
          <Panel>
            <div className="line">
              <strong className={session ? "recording-now" : "quiet"}>
                {session ? (session.beat.waiting ? t.waiting : session.beat.paused ? t.paused : t.recording) : t.ready}
              </strong>
              <span className="quiet">{session?.title}</span>
            </div>
            <div className="text-display" role="timer">
              {formatTime(session?.beat.at ?? 0)}
            </div>
            <Waveform label={t.wave} peaks={wave} position={session ? 1 : 0} height={120} />
            {(levels ?? [-60]).map((value, at, all) => (
              <LevelMeter
                key={at}
                label={all.length > 1 ? t.sides[at] : t.level}
                value={Math.max(-60, Math.min(0, value))}
              />
            ))}
            {hot && <Notice tone="warning" title={t.tooLoud} />}
            {session && session.beat.lost.length > 0 && <Notice tone="warning" title={t.lost} />}
            {session?.beat.failed && <Notice tone="negative" title={t.failed} />}
            {session ? (
              <div className="line">
                <Button icon="pin" onClick={() => run(() => library.markRecording(null, ""))}>
                  {t.mark}
                </Button>
                <span className="cb-row">
                  <Button onClick={() => setLeaving(true)}>{t.discard}</Button>
                  <Button icon="pause" onClick={() => run(() => library.pauseRecording(!session.beat.paused))}>
                    {session.beat.paused && !session.beat.waiting ? t.goOn : t.pause}
                  </Button>
                  <Button variant="primary" icon="stop" busy={busy} onClick={() => void finish()}>
                    {t.finish}
                  </Button>
                </span>
              </div>
            ) : (
              <div className="line">
                <span className="quiet text-small">{t.consent}</span>
                <Button variant="primary" icon="mic" busy={busy} disabled={!device} onClick={() => void start()}>
                  {t.start}
                </Button>
              </div>
            )}
            {session && <Marks marks={session.marks} />}
          </Panel>
        </div>
        <div className="stack">
          <Panel title={t.input}>
            {microphones.ready && !microphones.options.length && <Notice tone="warning" title={t.noDevice} />}
            <Select
              label={t.device}
              value={device}
              disabled={!!session}
              onChange={(event) => setPicked(event.target.value)}
              options={microphones.options}
            />
            <Select
              label={t.format}
              value={fine ? "24" : "16"}
              disabled={!!session}
              onChange={(event) => setFine(event.target.value === "24")}
              options={[
                { value: "24", label: t.formats.fine },
                { value: "16", label: t.formats.light },
              ]}
            />
            <Select
              label={t.channels}
              value={stereo ? "2" : "1"}
              disabled={!!session}
              onChange={(event) => setStereo(event.target.value === "2")}
              options={[
                { value: "1", label: t.mono },
                { value: "2", label: t.stereo },
              ]}
            />
            <Slider
              label={t.gain}
              min={-12}
              max={24}
              step={1}
              value={gain}
              format={(value) => fill(text.audio.decibels, { value: words.number(value) })}
              onChange={(value) => {
                setGain(value);
                if (session) void run(() => library.setRecordingGain(0, value));
              }}
            />
            <Toggle label={t.warn} checked={warn} onChange={setWarn} />
          </Panel>
          {!session && (
            <>
              <Panel title={t.after}>
                <TextField
                  label={t.name}
                  value={title}
                  maxLength={120}
                  placeholder={t.namePlaceholder}
                  onChange={(event) => setTitle(event.target.value)}
                />
                <Select
                  label={t.project}
                  value={place}
                  onChange={(event) => setProject(event.target.value)}
                  options={projects.map((one) => ({ value: one.id, label: one.name }))}
                />
                <Checkbox
                  label={t.transcribe}
                  hint={model ? undefined : t.noModel}
                  checked={transcribe && !!model}
                  disabled={!model}
                  onChange={setTranscribe}
                />
                <Checkbox label={t.clean} checked={clean} onChange={setClean} />
              </Panel>
              <Panel title={t.autoPause}>
                <Toggle label={t.pauseAfter} checked={pauses} onChange={setPauses} />
              </Panel>
            </>
          )}
        </div>
      </div>
      {leaving && <Discard onClose={() => setLeaving(false)} />}
    </>
  );
}

/** The last moments as bars. Each one is the loudest of its tenth of a second. */
function useWave(at: number, level: number) {
  const bars = useRef<number[]>([]);
  const last = useRef(0);
  if (at < last.current) bars.current = [];
  if (at !== last.current) {
    last.current = at;
    bars.current = [...bars.current, Math.max(0.02, (level + 60) / 60) ** 2].slice(-BARS);
  }
  return [...Array.from({ length: BARS - bars.current.length }, () => 0.02), ...bars.current];
}

export function NoProject({ title }: { title: string }) {
  const text = useText();
  return (
    <div className="alone">
      <h1 className="cb-hidden">{title}</h1>
      <EmptyState
        title={text.record.noProject}
        actions={
          <Button variant="primary" href={hrefOf({ page: "projects" })}>
            {text.nav.projects}
          </Button>
        }
      >
        {text.record.noProjectBody}
      </EmptyState>
    </div>
  );
}

/** The moments that were marked. What is written stays with the sentence that was being said. */
export function Marks({ marks }: { marks: { at: number; note: string }[] }) {
  const t = useText().record;
  const { library, run } = useDesk();
  if (!marks.length) return <p className="quiet text-small">{t.noMarks}</p>;
  return (
    <DataTable
      caption={t.marks}
      rows={marks}
      rowKey={(one) => String(one.at)}
      minWidth={200}
      columns={[
        { id: "at", label: t.markAt, width: 32, render: (one) => formatTime(one.at) },
        {
          id: "note",
          label: t.note,
          width: 68,
          render: (one) => (
            <Note key={one.at} value={one.note} onSave={(note) => run(() => library.markRecording(one.at, note))} />
          ),
        },
      ]}
    />
  );
}

function Note({ value, onSave }: { value: string; onSave: (note: string) => unknown }) {
  const t = useText().record;
  const [note, setNote] = useState(value);
  return (
    <TextField
      label={t.note}
      hideLabel
      value={note}
      maxLength={300}
      placeholder={t.notePlaceholder}
      onChange={(event) => setNote(event.target.value)}
      onBlur={() => note !== value && onSave(note)}
      onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
    />
  );
}

export function Discard({ onClose }: { onClose: () => void }) {
  const text = useText();
  const t = text.record;
  const { library, run } = useDesk();
  return (
    <Dialog
      open
      onClose={onClose}
      title={t.discardTitle}
      actions={
        <>
          <Button onClick={onClose}>{t.keep}</Button>
          <Button variant="danger" onClick={() => void run(() => library.dropRecording()).then(onClose)}>
            {t.discard}
          </Button>
        </>
      }
    >
      <p>{t.discardBody}</p>
    </Dialog>
  );
}

/** Recordings that a fall left behind. They are offered until a person decides. */
export function LeftRecordings({ projects }: { projects: { id: string; name: string }[] }) {
  const text = useText();
  const t = text.record;
  const words = useWords();
  const { library, run } = useDesk();
  const left = useRead((library) => library.readLeftRecordings(), "left", "recording").value;
  const [busy, setBusy] = useState<string | null>(null);
  const [forgetting, setForgetting] = useState<LeftRecording | null>(null);
  const shown = useRef<LeftRecording[]>([]);
  useEffect(() => {
    if (left) shown.current = left;
  }, [left]);
  // Levels arrive ten times in a second, and what is on the screen does not blink with them.
  const list = left ?? shown.current;
  const recover = async (one: LeftRecording) => {
    setBusy(one.id);
    const media = await run(() => library.recoverRecording(one.id, one.project ?? projects[0].id));
    setBusy(null);
    if (media) go({ page: "media", media, step: "transcript" });
  };
  return (
    <>
      {list.map((one) => (
        <Notice
          key={one.id}
          tone="warning"
          title={fill(t.leftTitle, { title: one.title })}
          actions={
            <>
              <Button onClick={() => setForgetting(one)}>{t.forget}</Button>
              <Button
                variant="strong"
                busy={busy === one.id}
                disabled={!projects.length}
                onClick={() => void recover(one)}
              >
                {t.recover}
              </Button>
            </>
          }
        >
          {fill(t.leftBody, { date: words.date(one.started), length: words.duration(one.length) })}
        </Notice>
      ))}
      {forgetting && (
        <Dialog
          open
          onClose={() => setForgetting(null)}
          title={t.forgetTitle}
          actions={
            <>
              <Button onClick={() => setForgetting(null)}>{text.common.cancel}</Button>
              <Button
                variant="danger"
                onClick={() => void run(() => library.forgetRecording(forgetting.id)).then(() => setForgetting(null))}
              >
                {t.forget}
              </Button>
            </>
          }
        >
          <p>{fill(t.forgetBody, { length: words.duration(forgetting.length) })}</p>
        </Dialog>
      )}
    </>
  );
}
