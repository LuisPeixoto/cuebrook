import {
  Button,
  Checkbox,
  Chip,
  DataTable,
  Dialog,
  EmptyState,
  fill,
  formatTime,
  IconButton,
  Notice,
  PageHeader,
  Panel,
  Progress,
  Segmented,
  Select,
  Slider,
  SpeakerName,
  TextArea,
  type Column,
} from "@cuebrook/ui";
import { useEffect, useRef, useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { DubChoice, DubLine, DubState, LayerView, Media, SoundFile } from "../../lib/library.ts";
import { go, hrefOf } from "../../lib/router.ts";
import { useSound } from "../../lib/sound.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { EditorTimeline } from "./EditorTimeline.tsx";
import { Film } from "./Film.tsx";

const tones = {
  original: "neutral",
  waiting: "neutral",
  fits: "positive",
  faster: "info",
  long: "negative",
  over: "warning",
} as const satisfies Record<DubState, string>;
/** The original voice cannot be lower than silence. */
const MUTE = -60;

export function Dubbing({ media, query }: { media: string; query: URLSearchParams }) {
  const text = useText();
  const t = text.dubbing;
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library");
  const layers = useRead((library) => library.readLayers(media), `layers ${media}`, "library", "tasks");
  if (!file.value || !layers.value) return <Reading problem={file.problem ?? layers.problem} />;
  const versions = layers.value.filter((one) => one.kind === "translation" && one.chosen && one.segments > 0);
  const layer = versions.find((one) => one.id === query.get("layer")) ?? versions[0];
  if (!layer)
    return (
      <div className="alone">
        <h1 className="cb-hidden">{text.steps.dubbing}</h1>
        <EmptyState
          title={t.empty}
          actions={
            <Button variant="primary" href={hrefOf({ page: "translate", media })}>
              {text.translation.new}
            </Button>
          }
        >
          {t.emptyBody}
        </EmptyState>
        <Ready />
      </div>
    );
  return <Studio key={layer.id} file={file.value} layer={layer} versions={versions} />;
}

function Studio({ file, layer, versions }: { file: Media; layer: LayerView; versions: LayerView[] }) {
  const text = useText();
  const t = text.dubbing;
  const words = useWords();
  const { library, run, live } = useDesk();
  const media = file.id;
  const { value: view, problem } = useRead(
    (library) => library.readDub(media, layer.id),
    `dub ${layer.id}`,
    "library",
    "text",
    "models",
  );
  const people = useRead((library) => library.readSpeakers(media), `speakers ${media}`, "library").value ?? [];
  const tasks = useRead((library) => library.readTasks(), "tasks", "tasks").value;
  const task = tasks?.find(
    (one) => one.kind === "dub" && one.media === media && ["waiting", "running"].includes(one.state),
  );
  const going = task && live.tasks[task.id];
  const [draft, setDraft] = useState<DubChoice | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const [writing, setWriting] = useState<DubLine | null>(null);
  const [watching, setWatching] = useState(false);
  const [kind, setKind] = useState<SoundFile>("mp3");
  const dubbed = useSound(media, 0, { of: "dub", layer: layer.id });
  const original = useSound(media);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  // It begins where someone speaks, and not in the silence before.
  const first = view?.lines[0]?.from;
  useEffect(() => {
    if (first === undefined) return;
    for (const one of [dubbed, original]) if (one.now().at === 0) one.seek(first);
  }, [first, dubbed, original]);
  if (!view) return <Reading problem={problem} />;
  const choice = draft ?? view.choice;
  const change = (part: Partial<DubChoice>, now = false) => {
    const next = { ...choice, ...part };
    setDraft(next);
    clearTimeout(timer.current);
    const save = () => void run(() => library.setDub(layer.id, next)).then(() => setDraft(null));
    if (now) save();
    else timer.current = setTimeout(save, 400);
  };
  const missing = view.lines.filter((one) => one.state === "waiting").length;
  const long = view.lines.filter((one) => one.state === "long");
  const line = view.lines.find((one) => one.segment === chosen) ?? long[0];
  const heard = view.mixed ? dubbed : original;
  const speaker = (id: string | null) => people.find((one) => one.id === id);
  const make = (only: string[]) =>
    run(async () => {
      clearTimeout(timer.current);
      await library.setDub(layer.id, choice);
      await library.makeDub(layer.id, only);
    });
  const seconds = (value: number) => words.number(value / 1000, 1);
  const language = words.language(layer.language);
  const columns: Column<DubLine>[] = [
    { id: "time", label: t.time, width: 11, render: (one) => formatTime(one.from) },
    {
      id: "speaker",
      label: t.speaker,
      width: 13,
      render: (one) => {
        const who = speaker(one.speaker);
        return who ? <SpeakerName tone={who.tone}>{who.name.split(" ")[0]}</SpeakerName> : "";
      },
    },
    {
      id: "text",
      label: t.text,
      width: 35,
      render: (one) => (
        <span className="stacked">
          <span lang={layer.language} dir="auto">
            {one.text}
          </span>
          {one.ownText && <small className="quiet">{t.ownText}</small>}
          {one.doubtful && <small className="quiet">{t.doubtful}</small>}
        </span>
      ),
    },
    {
      id: "length",
      label: t.length,
      width: 13,
      render: (one) =>
        one.length === null ? "" : fill(t.lengthOf, { length: seconds(one.length), room: seconds(one.room) }),
    },
    {
      id: "state",
      label: t.state,
      width: 13,
      render: (one) => <Chip tone={tones[one.state]}>{t.states[one.state]}</Chip>,
    },
    {
      id: "actions",
      label: "",
      width: 15,
      align: "end",
      render: (one) => (
        <span className="cb-row">
          <IconButton
            icon="play"
            label={t.hear}
            disabled={!view.mixed}
            onClick={() => (
              setChosen(one.segment),
              dubbed.play(one.from, one.from + Math.max(one.room, one.length ?? 0))
            )}
          />
          <IconButton
            icon="edit"
            label={t.editText}
            disabled={one.state === "original"}
            onClick={() => (setChosen(one.segment), setWriting(one))}
          />
        </span>
      ),
    },
  ];
  const ready = view.installed && view.speaks;
  const everyone = Object.keys(view.voices);
  const needed = line?.natural ? line.natural / line.room : 1;
  return (
    <>
      <PageHeader
        title={fill(t.title, { language })}
        description={t.description}
        actions={
          <>
            {versions.length > 1 && (
              <Select
                label={t.language}
                hideLabel
                value={layer.id}
                onChange={(event) => go({ page: "media", media, step: "dubbing" }, { layer: event.target.value })}
                options={versions.map((one) => ({ value: one.id, label: words.language(one.language) }))}
              />
            )}
            {file.probe.video && (
              <Button icon="film" disabled={!view.mixed} aria-pressed={watching} onClick={() => setWatching(!watching)}>
                {watching ? t.hideVideo : t.watch}
              </Button>
            )}
            <Button
              variant="primary"
              disabled={!ready || !!task || (view.mixed && !missing)}
              onClick={() => void make([])}
            >
              {missing ? fill(t.make, { lines: words.count(missing, text.counts.passages) }) : t.mix}
            </Button>
          </>
        }
      />
      {!view.speaks && <Notice tone="warning" title={fill(t.noLanguage, { language })} />}
      {view.speaks && !view.installed && <VoiceModel />}
      {task && (
        <Panel>
          <Progress label={t.making} hint={t.makingHint} value={going ? (going.done / going.total) * 100 : 0} />
        </Panel>
      )}
      <div className="with-side">
        <div className="stack">
          {watching && view.mixed && <Film media={file} sound={dubbed} />}
          <Panel
            title={t.lines}
            actions={long.length > 0 && <Chip tone="negative">{words.count(long.length, t.longOnes)}</Chip>}
          >
            <DataTable
              caption={t.lines}
              rows={view.lines}
              rowKey={(one) => one.segment}
              selected={line?.segment}
              minWidth={760}
              columns={columns}
            />
          </Panel>
          {line && (line.state === "long" || line.state === "over" || choice.accepted[line.segment]) && (
            <Panel title={fill(t.lineAt, { time: formatTime(line.from) })}>
              <div className="line">
                <span>
                  {fill(t.tooLong, { extra: seconds(Math.max(0, (line.length ?? 0) - line.room)) })} {t.decide}
                </span>
                <span className="cb-row">
                  <Button
                    disabled={needed > 1.4}
                    onClick={() => change({ accepted: { ...choice.accepted, [line.segment]: "faster" } }, true)}
                  >
                    {fill(t.faster, { percent: words.number(Math.ceil((needed - 1) * 100)) })}
                  </Button>
                  <Button onClick={() => setWriting(line)}>{t.editText}</Button>
                  <Button
                    variant="quiet"
                    onClick={() => change({ accepted: { ...choice.accepted, [line.segment]: "over" } }, true)}
                  >
                    {t.letIt}
                  </Button>
                </span>
              </div>
            </Panel>
          )}
        </div>
        <div className="stack">
          <Panel title={t.voices}>
            {everyone.map((id) => (
              <div key={id} className="stack-tight">
                <SpeakerName tone={speaker(id)?.tone ?? 1}>{speaker(id)?.name ?? t.everyone}</SpeakerName>
                <Select
                  label={fill(t.voiceOf, { name: speaker(id)?.name ?? t.everyone })}
                  hideLabel
                  value={(id in choice.voices ? choice.voices[id] : view.voices[id]) ?? "original"}
                  onChange={(event) =>
                    change(
                      {
                        voices: {
                          ...view.voices,
                          ...choice.voices,
                          [id]: event.target.value === "original" ? null : event.target.value,
                        },
                      },
                      true,
                    )
                  }
                  options={[
                    ...view.ready.map((name) => ({
                      value: name,
                      label: fill(name.startsWith("F") ? t.female : t.male, { number: name.slice(1) }),
                    })),
                    { value: "original", label: t.keepOriginal },
                  ]}
                />
              </div>
            ))}
            <Slider
              label={t.pace}
              min={0}
              max={30}
              step={1}
              value={choice.faster}
              format={(value) => fill(t.paceValue, { percent: value })}
              onChange={(faster) => change({ faster })}
            />
          </Panel>
          <Panel title={t.mixing}>
            <Checkbox
              label={t.separate}
              hint={view.separates ? t.separateHint : t.separateMissing}
              checked={choice.separate && view.separates}
              disabled={!view.separates}
              onChange={(separate) => change({ separate }, true)}
            />
            <Slider
              label={choice.separate ? t.originalVoice : t.originalSound}
              min={MUTE}
              max={0}
              step={1}
              value={choice.original}
              format={(value) =>
                value <= MUTE ? text.audio.mute : fill(text.audio.decibels, { value: words.number(value) })
              }
              onChange={(value) => change({ original: value })}
            />
            {choice.separate && (
              <>
                <Slider
                  label={text.audio.rest}
                  min={-40}
                  max={6}
                  step={1}
                  value={choice.rest}
                  format={(value) => fill(text.audio.decibels, { value: words.number(value) })}
                  onChange={(rest) => change({ rest })}
                />
                <Checkbox label={t.duck} checked={choice.duck} onChange={(duck) => change({ duck }, true)} />
              </>
            )}
          </Panel>
          <Panel title={t.realVoice}>
            <p>{t.realVoiceBody}</p>
          </Panel>
          <Panel title={t.mark}>
            <p>{t.markBody}</p>
          </Panel>
          <Panel title={text.steps.export}>
            <Segmented
              label={text.audio.format}
              value={kind}
              onChange={(value) => setKind(value as SoundFile)}
              options={(["mp3", "wav", "flac"] as const).map((value) => ({ value, label: text.audio.formats[value] }))}
            />
            <Button
              icon="down"
              full
              disabled={!view.mixed || !!task}
              onClick={() =>
                run(() => library.saveDub(layer.id, kind, `${file.name}, ${language}`, text.audio.saveTitle))
              }
            >
              {t.save}
            </Button>
            {file.probe.video && <a href={hrefOf({ page: "media", media, step: "video" })}>{t.inVideo}</a>}
          </Panel>
        </div>
      </div>
      <EditorTimeline
        sound={heard}
        duration={file.probe.duration ?? 1}
        onStep={(step) => {
          const at = heard.now().at;
          const now = view.lines.findLastIndex((one) => one.from <= at);
          const next = view.lines[Math.min(view.lines.length - 1, Math.max(0, now + step))];
          if (next) heard.seek(next.from);
        }}
        onPick={(_, id) => {
          const one = view.lines.find((item) => item.segment === id);
          if (!one) return;
          setChosen(one.segment);
          heard.seek(one.from);
        }}
        tracks={[
          {
            id: "dub",
            label: text.steps.dubbing,
            tone: 2,
            active: line?.segment,
            cues: view.lines
              .filter((one) => one.length !== null)
              .map((one) => ({ id: one.segment, start: one.from, end: one.from + one.length!, label: one.text })),
          },
          {
            id: "original",
            label: t.originalTrack,
            tone: 1,
            active: line?.segment,
            cues: view.lines.map((one) => ({ id: one.segment, start: one.from, end: one.to, label: one.text })),
          },
        ]}
      />
      {writing && (
        <OwnText
          line={writing}
          language={layer.language}
          own={choice.texts[writing.segment]}
          onClose={() => setWriting(null)}
          onSave={(said) => {
            const { [writing.segment]: _old, ...texts } = choice.texts;
            const { [writing.segment]: _was, ...accepted } = choice.accepted;
            change({ texts: said ? { ...texts, [writing.segment]: said } : texts, accepted }, true);
            setWriting(null);
          }}
        />
      )}
      <Ready />
    </>
  );
}

/** Another text only for the voice. The translation and the subtitles stay as they are. */
function OwnText(props: {
  line: DubLine;
  language: string;
  own: string | undefined;
  onSave: (text: string) => void;
  onClose: () => void;
}) {
  const { line, language, own, onSave, onClose } = props;
  const text = useText();
  const t = text.dubbing;
  const [said, setSaid] = useState(line.text);
  return (
    <Dialog
      open
      onClose={onClose}
      title={t.editText}
      actions={
        <>
          {own !== undefined && <Button onClick={() => onSave("")}>{t.useTranslation}</Button>}
          <Button onClick={onClose}>{text.common.cancel}</Button>
          <Button variant="primary" disabled={!said.trim() || said === line.text} onClick={() => onSave(said.trim())}>
            {text.common.save}
          </Button>
        </>
      }
    >
      <TextArea
        label={t.text}
        hint={t.editHint}
        autoFocus
        lang={language}
        rows={4}
        value={said}
        maxLength={2000}
        onChange={(event) => setSaid(event.target.value)}
      />
    </Dialog>
  );
}

/** What is missing to speak, with what its licence asks. */
function VoiceModel() {
  const text = useText();
  const t = text.dubbing;
  const words = useWords();
  const { library, run, live } = useDesk();
  const models = useRead((library) => library.readModels(), "models", "models").value;
  const model = models?.models.find((one) => one.kind === "speaking");
  if (!models || !model) return null;
  if (model.arriving !== null)
    return <Progress label={model.name} value={((live.models[model.id] ?? model.arriving) / model.size) * 100} />;
  return (
    <Notice
      tone="info"
      title={t.noVoice}
      actions={
        <Button variant="strong" disabled={models.offline} onClick={() => run(() => library.downloadModel(model.id))}>
          {text.models.download}
        </Button>
      }
    >
      {fill(t.noVoiceBody, { size: words.size(model.size) })} {t.licence}
    </Notice>
  );
}
