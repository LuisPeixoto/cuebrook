import {
  Button,
  Checkbox,
  Chip,
  DataTable,
  Dialog,
  EmptyState,
  Equalizer,
  fill,
  formatTime,
  IconButton,
  KeyValues,
  Notice,
  PageHeader,
  Panel,
  Progress,
  RadioCards,
  Segmented,
  Select,
  Slider,
  SpanTrack,
  TextField,
  Toggle,
  useUiText,
  Waveform,
} from "@cuebrook/ui";
import { useEffect, useMemo, useRef, useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { SoundFile, SoundLevel, SoundView, Treatment } from "../../lib/library.ts";
import { useSound, useSpot } from "../../lib/sound.ts";
import {
  bands,
  nothing,
  presets,
  removedOf,
  sameAs,
  silencesOver,
  toOriginal,
  toTreated,
  type Ready as Preset,
} from "../../lib/treatment.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { usePlugins } from "../../lib/use-plugins.ts";
import { useWords } from "../../lib/words.ts";
import { useSending } from "../Mind.tsx";

const BARS = 240;
/** The lowest place of a volume slider is no sound at all. */
const MUTE = -40;
const peaksOf = (wave: [number, number][] | null | undefined) =>
  wave?.map(([low, high]) => Math.max(-low, high) / 127) ?? [];

export function Audio({ media }: { media: string }) {
  const text = useText();
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library");
  const view = useRead((library) => library.readSound(media), `treatment ${media}`, "library", "models");
  if (!file.value || !view.value) return <Reading problem={file.problem ?? view.problem} />;
  if (!file.value.chosen)
    return (
      <div className="alone">
        <h1 className="cb-hidden">{text.audio.title}</h1>
        <EmptyState title={text.audio.noSound}>{file.value.name}</EmptyState>
        <Ready />
      </div>
    );
  return <Bench media={media} name={file.value.name} duration={file.value.probe.duration ?? 1} view={view.value} />;
}

/** The choices with their history. They are kept as they change, so leaving the screen loses nothing. */
function useChoices(media: string, view: SoundView) {
  const { library, run } = useDesk();
  const [steps, setSteps] = useState([view.choice.treatment]);
  const [at, setAt] = useState(0);
  const [beforeText, setBeforeText] = useState(view.choice.beforeText);
  const treatment = steps[at];
  const kept = useRef(JSON.stringify(view.choice));
  useEffect(() => {
    const choice = { treatment, beforeText };
    if (JSON.stringify(choice) === kept.current) return;
    const timer = setTimeout(() => {
      kept.current = JSON.stringify(choice);
      void run(() => library.setSound(media, choice));
    }, 300);
    return () => clearTimeout(timer);
  }, [treatment, beforeText, library, media, run]);
  return {
    treatment,
    beforeText,
    setBeforeText,
    /** Waits for nothing: what comes next needs the choice to be there. */
    keep: () => {
      kept.current = JSON.stringify({ treatment, beforeText });
      return library.setSound(media, { treatment, beforeText });
    },
    change: (part: Partial<Treatment>) => {
      const next = { ...treatment, ...part };
      // A slider on its way is one step, and not a hundred.
      const same =
        at > 0 && Object.keys(part).length === 1 && Object.keys(part)[0] === moving(steps[at - 1], treatment);
      const before = steps.slice(0, same ? at : at + 1);
      setSteps([...before, next].slice(-100));
      setAt(Math.min(before.length, 99));
    },
    undo: at > 0 ? () => setAt(at - 1) : undefined,
    redo: at < steps.length - 1 ? () => setAt(at + 1) : undefined,
  };
}

/** The only choice that changed between two steps, when it is a number that slides. */
function moving(before: Treatment, now: Treatment) {
  const keys = (Object.keys(now) as (keyof Treatment)[]).filter((key) => before[key] !== now[key]);
  const [key] = keys;
  const slides = ["noise", "gain", "speed", "pitch", "equalizer", "stems", "silence"].includes(key);
  return keys.length === 1 && slides && before[key] !== null && now[key] !== null ? key : null;
}

function Bench(props: { media: string; name: string; duration: number; view: SoundView }) {
  const { media, name, duration, view } = props;
  const text = useText();
  const t = text.audio;
  const words = useWords();
  const ui = useUiText();
  const { library, run, live } = useDesk();
  const choices = useChoices(media, view);
  const { treatment, change } = choices;
  const { heard, treated } = view;
  const tasks = useRead((library) => library.readTasks(), "tasks", "tasks").value;
  const task = tasks?.find(
    (one) => one.kind === "sound" && one.media === media && (one.state === "running" || one.state === "waiting"),
  );
  const going = task && live.tasks[task.id];
  const [asked, setAsked] = useState<"listen" | "treat" | "save" | null>(null);
  useEffect(() => {
    if (tasks && !task) setAsked(null);
  }, [tasks, task]);
  const [which, setWhich] = useState<"original" | "treated">("original");
  const original = useSound(media);
  const copy = useSound(media, 0, { of: "treated" });
  const hearing = which === "treated" && treated ? copy : original;
  const playing = useSpot(hearing, (spot) => spot.playing);
  const spot = useSpot(hearing, (spot) => spot.at);
  /** Every time on this screen is of the original. */
  const at = hearing === copy && treated ? toOriginal(treated.map, spot) : spot;
  const seek = (time: number) => hearing.seek(hearing === copy && treated ? toTreated(treated.map, time) : time);
  const [chosen, choose] = useState<[number, number] | null>(null);
  const range = chosen && ([Math.round(chosen[0] * duration), Math.round(chosen[1] * duration)] as [number, number]);
  const [kind, setKind] = useState<SoundFile>("mp3");
  const [withTreatment, setWithTreatment] = useState(false);
  const [saved, setSaved] = useState(false);
  const [naming, setNaming] = useState(false);

  const wave = useRead((library) => library.readWaveform(media, 0, duration, BARS), `whole ${media}`, "library").value;
  const length = view.treatedLength ?? 0;
  const madeKey = treated ? JSON.stringify(treated.treatment) : "";
  const made = useRead(
    async (library) => (length ? library.readTreatedWaveform(media, 0, length, BARS) : null),
    `treated ${media} ${length} ${madeKey}`,
    "library",
  ).value;
  const peaks = useMemo(() => peaksOf(wave), [wave]);
  const madePeaks = useMemo(() => peaksOf(made), [made]);
  const decibels = (value: number) => fill(t.decibels, { value: words.number(value, 1) });
  const level = (of: SoundLevel) =>
    of.loudness === null
      ? fill(t.levelSilent, { peak: decibels(of.peak) })
      : fill(t.level, {
          peak: decibels(of.peak),
          loudness: fill(t.lufs, { value: words.number(of.loudness, 1) }),
        });

  const empty = JSON.stringify(treatment) === JSON.stringify(nothing);
  const current = !!treated && JSON.stringify(treated.treatment) === JSON.stringify(treatment);
  const plugins = usePlugins("audio");
  const sending = useSending();
  const treat = async () => {
    setWhich("original");
    setAsked("treat");
    await run(async () => {
      await choices.keep();
      await library.treatSound(media);
    });
  };
  /** A plugin that uses the internet can send the sound, so it is asked before. */
  const apply = () => {
    const plugin = plugins.ready.find((one) => one.id === treatment.plugin);
    const what = fill(text.transcribe.sendsAudio, { duration: words.duration(duration) });
    const away = plugins.isAway(plugin) ? { ...plugin!, textPrice: null } : undefined;
    sending.ask([away], 0, () => void treat(), what);
  };
  const listen = () => {
    setAsked("listen");
    void run(() => library.listenToSound(media));
  };
  const save = async (how: Treatment, parts: [number, number][]) => {
    const title = parts.length > 1 ? t.folderTitle : t.saveTitle;
    const count = await run(() => library.saveSound(media, how, parts, kind, title));
    if (count) {
      setAsked("save");
      setSaved(true);
    }
  };
  const how = withTreatment ? treatment : { ...nothing, cuts: treatment.cuts };
  const over = treatment.silence ?? { over: 1500, rest: 300 };
  const gone = heard && silencesOver(heard.silences, over.over, over.rest);
  const removed: [number, number][] = current && treated ? removedOf(treated.map, duration) : treatment.cuts;
  const noise = heard?.noises.flatMap((one) => (one.kind === "hum" ? [] : one.places)) ?? [];

  return (
    <>
      <PageHeader
        title={t.title}
        description={fill(t.description, { name, track: t.tracks[view.channels > 1 ? 1 : 0] })}
        actions={
          <>
            <Segmented
              label={t.which}
              value={which}
              onChange={(value) => {
                const time = at;
                hearing.pause();
                setWhich(value as "original" | "treated");
                if (value === "treated" && treated) copy.seek(toTreated(treated.map, time));
                else original.seek(time);
              }}
              options={[
                { value: "original", label: t.original },
                { value: "treated", label: t.treated, disabled: !treated },
              ]}
            />
            <IconButton icon="undo" label={t.undo} disabled={!choices.undo} onClick={() => choices.undo?.()} />
            <IconButton icon="redo" label={t.redo} disabled={!choices.redo} onClick={() => choices.redo?.()} />
            <Button variant="primary" disabled={empty || current || !!task} onClick={apply}>
              {t.apply}
            </Button>
          </>
        }
      />
      {task && (
        <Panel>
          <Progress
            label={asked === "listen" ? t.analysing : asked === "save" ? text.task.treating : t.applying}
            value={going ? (going.done / going.total) * 100 : 0}
            hint={asked === "save" ? t.saving : undefined}
          />
        </Panel>
      )}
      {saved && !task && (
        <Notice
          tone="info"
          title={t.saving}
          actions={<Button onClick={() => setSaved(false)}>{text.problems.close}</Button>}
        />
      )}
      <div className="with-side">
        <div className="stack">
          <Panel>
            {heard && <p className="level quiet text-small">{level(heard.level)}</p>}
            <SpanTrack label={t.original} from={0} to={duration}>
              <Waveform
                label={t.original}
                peaks={peaks.length ? peaks : [0]}
                position={at / duration}
                duration={duration / 1000}
                height={90}
                muted={hearing === copy}
                onSeek={(place) => seek(place * duration)}
                selection={chosen}
                onSelect={choose}
              />
            </SpanTrack>
            {treated && <p className="level quiet text-small">{level(treated.level)}</p>}
            <SpanTrack label={t.treated} from={0} to={duration}>
              {treated ? (
                <Waveform
                  label={t.treated}
                  peaks={madePeaks.length ? madePeaks : [0]}
                  position={toTreated(treated.map, at) / Math.max(1, length)}
                  duration={length / 1000}
                  height={90}
                  muted={hearing === original}
                  onSeek={(place) => seek(toOriginal(treated.map, place * length))}
                />
              ) : (
                <p className="quiet">{t.notYet}</p>
              )}
            </SpanTrack>
            {treated && !current && !empty && <p className="quiet text-small">{t.outdated}</p>}
            {(heard || removed.length > 0) && (
              <div className="stack-tight">
                {heard && (
                  <>
                    <SpanTrack label={t.speech} spans={heard.speech} from={0} to={duration} tone="positive" />
                    <SpanTrack label={t.silence} spans={heard.silences} from={0} to={duration} />
                    <SpanTrack label={t.noise} spans={noise} from={0} to={duration} tone="warning" />
                  </>
                )}
                {removed.length > 0 && <SpanTrack label={t.removed} spans={removed} from={0} to={duration} />}
              </div>
            )}
            <div className="line">
              <span className="cb-row">
                <IconButton icon="prev" label={t.back} onClick={() => seek(Math.max(0, at - 5000))} />
                <IconButton
                  icon={playing ? "pause" : "play"}
                  label={playing ? ui.pause : ui.play}
                  filled
                  onClick={() => hearing.toggle()}
                />
                <IconButton icon="next" label={t.forward} onClick={() => seek(Math.min(duration, at + 5000))} />
                <span>{fill(t.of, { at: formatTime(at), total: formatTime(duration) })}</span>
              </span>
              <span className="cb-row">
                <Button
                  icon="cut"
                  disabled={at < 500 || at > duration - 500 || !!task}
                  onClick={() =>
                    void save(how, [
                      [0, Math.round(at)],
                      [Math.round(at), Math.round(duration)],
                    ])
                  }
                >
                  {t.split}
                </Button>
                <Button
                  disabled={!range}
                  onClick={() => {
                    change({ cuts: [...treatment.cuts, range!].sort((a, b) => a[0] - b[0]) });
                    choose(null);
                  }}
                >
                  {t.cut}
                </Button>
                <Button icon="down" disabled={!range || !!task} onClick={() => void save(how, [range!])}>
                  {t.extract}
                </Button>
              </span>
            </div>
            <div className="line">
              <span className="quiet text-small">
                {range ? fill(t.chosen, { from: formatTime(range[0]), to: formatTime(range[1]) }) : t.extractHint}
              </span>
              <span className="cb-row">
                <Checkbox
                  label={t.withTreatment}
                  checked={withTreatment}
                  onChange={setWithTreatment}
                  disabled={empty}
                />
                <Segmented
                  label={t.format}
                  value={kind}
                  onChange={(value) => setKind(value as SoundFile)}
                  options={(["mp3", "wav", "flac"] as const).map((value) => ({ value, label: t.formats[value] }))}
                />
              </span>
            </div>
          </Panel>
          {heard ? (
            <div className="tiles">
              <Panel title={t.noises}>
                {heard.noises.length ? (
                  <DataTable
                    caption={t.noises}
                    minWidth={200}
                    rows={heard.noises}
                    rowKey={(one) => one.kind}
                    columns={[
                      {
                        id: "kind",
                        label: t.kind,
                        width: 43,
                        render: (one) =>
                          one.hertz
                            ? fill(t.hum, { hertz: one.hertz })
                            : (t.kinds[one.kind as keyof typeof t.kinds] ?? one.kind),
                      },
                      {
                        id: "places",
                        label: t.places,
                        width: 29,
                        align: "end",
                        render: (one) => words.number(one.places.length),
                      },
                      {
                        id: "hear",
                        label: "",
                        width: 28,
                        align: "end",
                        render: (one) => (
                          <Button
                            onClick={() => {
                              setWhich("original");
                              // Each click goes to the next place.
                              const next = one.places.find(([from]) => from > at + 50) ?? one.places[0];
                              original.play(next[0], Math.min(next[1], next[0] + 6000));
                            }}
                          >
                            {t.hear}
                          </Button>
                        ),
                      },
                    ]}
                  />
                ) : (
                  <p>{t.noNoises}</p>
                )}
                <p className="quiet text-small">{t.noNoisesHint}</p>
              </Panel>
              <Panel title={t.silences}>
                <KeyValues
                  items={[
                    {
                      label: fill(t.above, { time: fill(t.seconds, { count: words.number(over.over / 1000, 1) }) }),
                      value: words.count(gone!.count, text.counts.passages),
                    },
                    { label: t.timeRemoved, value: words.duration(gone!.time) },
                  ]}
                />
                <Slider
                  label={t.removeAbove}
                  min={0.5}
                  max={5}
                  step={0.1}
                  value={over.over / 1000}
                  format={(value) => fill(t.seconds, { count: words.number(value, 1) })}
                  onChange={(value) => change({ silence: { ...over, over: Math.round(value * 1000) } })}
                />
                <Checkbox
                  label={t.breath}
                  checked={over.rest > 0}
                  onChange={(on) => change({ silence: { ...over, rest: on ? 300 : 0 } })}
                />
              </Panel>
              <Stems view={view} treatment={treatment} change={change}>
                <Button
                  full
                  disabled={!view.separates || !!task}
                  onClick={() =>
                    void save({ ...nothing, stems: { voice: 0, rest: null } }, [[0, Math.round(duration)]])
                  }
                >
                  {t.onlyVoice}
                </Button>
              </Stems>
            </div>
          ) : (
            <Panel title={t.analyseTitle}>
              <p className="quiet">{t.analyseBody}</p>
              <span>
                <Button icon="wave" disabled={!!task} onClick={listen}>
                  {t.analyse}
                </Button>
              </span>
            </Panel>
          )}
          <Panel title={t.times}>
            <p>{t.timesBody}</p>
          </Panel>
          <Panel title={t.when}>
            <RadioCards
              label={t.when}
              hideLabel
              columns={2}
              value={choices.beforeText && !empty ? "treated" : "original"}
              onChange={(value) => choices.setBeforeText(value === "treated")}
              options={[
                { value: "treated", label: t.useTreated, hint: t.useTreatedHint, disabled: empty },
                { value: "original", label: t.useOriginal, hint: t.useOriginalHint },
              ]}
            />
          </Panel>
        </div>
        <Tools view={view} treatment={treatment} change={change} onSave={() => setNaming(true)} />
      </div>
      {naming && <SaveTreatment treatment={treatment} onClose={() => setNaming(false)} />}
      {sending.dialog}
      <Ready />
    </>
  );
}

function Stems(props: {
  view: SoundView;
  treatment: Treatment;
  change: (part: Partial<Treatment>) => void;
  children: React.ReactNode;
}) {
  const { view, treatment, change, children } = props;
  const text = useText();
  const t = text.audio;
  const words = useWords();
  const stems = treatment.stems;
  const show = (value: number) => (value <= MUTE ? t.mute : fill(t.decibels, { value: words.number(value, 1) }));
  return (
    <Panel title={t.stems}>
      {view.separates ? (
        stems ? (
          (["voice", "rest"] as const).map((one) => (
            <Slider
              key={one}
              label={t[one]}
              min={MUTE}
              max={12}
              step={1}
              value={stems[one] ?? MUTE}
              format={show}
              onChange={(value) => change({ stems: { ...stems, [one]: value <= MUTE ? null : value } })}
            />
          ))
        ) : (
          <>
            <p className="quiet">{t.stemsOff}</p>
            <Toggle label={t.stems} checked={false} onChange={() => change({ stems: { voice: 0, rest: -18 } })} />
          </>
        )
      ) : (
        <SoundModel />
      )}
      {children}
    </Panel>
  );
}

/** What is missing to take a voice out of everything else. */
function SoundModel() {
  const t = useText().audio;
  const text = useText();
  const words = useWords();
  const { library, run, live } = useDesk();
  const models = useRead((library) => library.readModels(), "models", "models").value;
  const model = models?.models.find((one) => one.kind === "sound");
  if (!models || !model || model.state === "installed") return null;
  if (model.arriving !== null)
    return <Progress label={model.name} value={((live.models[model.id] ?? model.arriving) / model.size) * 100} />;
  return (
    <>
      <p>{t.stemsModel}</p>
      <p className="quiet text-small">{fill(t.stemsModelBody, { size: words.size(model.size) })}</p>
      <Button disabled={models.offline} onClick={() => run(() => library.downloadModel(model.id))}>
        {text.models.download}
      </Button>
    </>
  );
}

function Tools(props: {
  view: SoundView;
  treatment: Treatment;
  change: (part: Partial<Treatment>) => void;
  onSave: () => void;
}) {
  const { view, treatment, change, onSave } = props;
  const text = useText();
  const t = text.audio;
  const words = useWords();
  const { library, run } = useDesk();
  const strength = treatment.noise ?? 55;
  const plugins = usePlugins("audio");
  const own = view.saved.find((one) => sameAs(one.treatment, treatment));
  const ready = (Object.keys(presets) as Preset[]).find((one) => sameAs(presets[one], treatment));
  const targets = [
    { value: "-16", label: t.targets.web },
    { value: "-14", label: t.targets.video },
    { value: "-23", label: t.targets.tv },
  ];
  const isolated = treatment.stems?.voice === 0 && treatment.stems.rest === null;
  return (
    <Panel title={t.tools}>
      <Select
        label={t.preset}
        value={own?.id ?? ready ?? ""}
        onChange={(event) => {
          const value = event.target.value;
          const next = view.saved.find((one) => one.id === value)?.treatment ?? presets[value as Preset];
          // What was cut by hand belongs to this file, and stays.
          if (next) change({ ...next, cuts: treatment.cuts });
        }}
        options={[
          { value: "", label: t.custom },
          ...(Object.keys(presets) as Preset[]).map((one) => ({
            value: one,
            label: t.presets[one],
            disabled: one === "music" && !view.separates,
          })),
          ...view.saved.map((one) => ({ value: one.id, label: one.name })),
        ]}
      />
      {own && (
        <span>
          <Button icon="trash" onClick={() => run(() => library.removeTreatment(own.id))}>
            {t.removePreset}
          </Button>
        </span>
      )}
      {(plugins.ready.length > 0 || treatment.plugin) && (
        <Select
          label={text.plugins.useSound}
          value={treatment.plugin ?? ""}
          onChange={(event) => change({ plugin: event.target.value || null })}
          options={[
            { value: "", label: text.plugins.noSound },
            ...plugins.ready.map((one) => ({ value: one.id, label: one.name })),
            // The one that was chosen can be off now. It is still what is written here.
            ...(treatment.plugin && !plugins.ready.some((one) => one.id === treatment.plugin)
              ? [{ value: treatment.plugin, label: treatment.plugin }]
              : []),
          ]}
        />
      )}
      <div className="treatments">
        <div>
          <Toggle
            label={t.reduceNoise}
            checked={treatment.noise !== null}
            onChange={(on) => change({ noise: on ? strength : null })}
          />
          {treatment.noise !== null && (
            <Slider
              label={t.strength}
              min={5}
              max={100}
              step={5}
              value={strength}
              format={(value) => t.strengths[value >= 95 ? 3 : value >= 70 ? 2 : value >= 35 ? 1 : 0]}
              onChange={(noise) => change({ noise })}
            />
          )}
        </div>
        <div>
          <Toggle label={t.reduceReverb} checked={treatment.reverb} onChange={(reverb) => change({ reverb })} />
        </div>
        <div>
          <Toggle
            label={t.isolate}
            checked={isolated}
            disabled={!view.separates}
            onChange={(on) => change({ stems: on ? { voice: 0, rest: null } : null })}
          />
        </div>
        <div>
          <Toggle
            label={t.removeSilence}
            checked={treatment.silence !== null}
            onChange={(on) => change({ silence: on ? { over: 1500, rest: 300 } : null })}
          />
        </div>
        <div>
          <Toggle
            label={t.normalise}
            checked={treatment.loudness !== null}
            onChange={(on) => change({ loudness: on ? -16 : null })}
          />
          {treatment.loudness !== null && (
            <Select
              label={t.normalise}
              hideLabel
              value={String(treatment.loudness)}
              onChange={(event) => change({ loudness: Number(event.target.value) })}
              options={
                targets.some((one) => one.value === String(treatment.loudness))
                  ? targets
                  : [
                      ...targets,
                      {
                        value: String(treatment.loudness),
                        label: fill(t.lufs, { value: words.number(treatment.loudness, 1) }),
                      },
                    ]
              }
            />
          )}
        </div>
        <div>
          <Toggle
            label={t.gain}
            hint={treatment.loudness !== null ? t.gainOff : undefined}
            checked={treatment.gain !== null}
            disabled={treatment.loudness !== null}
            onChange={(on) => change({ gain: on ? 2 : null })}
          />
          {treatment.gain !== null && treatment.loudness === null && (
            <Slider
              label={t.gain}
              min={-20}
              max={20}
              step={0.5}
              value={treatment.gain}
              format={(value) => fill(t.decibels, { value: words.number(value, 1) })}
              onChange={(gain) => change({ gain })}
            />
          )}
        </div>
        <div>
          <Toggle
            label={t.equalizer}
            checked={treatment.equalizer !== null}
            onChange={(on) => change({ equalizer: on ? bands.map(() => 0) : null })}
          />
          {treatment.equalizer && (
            <Equalizer
              label={t.equalizer}
              bands={bands.map((hertz) => ({
                id: String(hertz),
                label: hertz >= 1000 ? `${hertz / 1000}k` : String(hertz),
                name: fill(t.hertz, { count: hertz }),
              }))}
              values={treatment.equalizer}
              format={(value) => fill(t.decibels, { value: words.number(value, 1) })}
              onChange={(equalizer) => change({ equalizer })}
            />
          )}
        </div>
        <div>
          <Toggle
            label={t.speed}
            checked={treatment.speed !== null}
            onChange={(on) => change({ speed: on ? 1 : null })}
          />
          {treatment.speed !== null && (
            <Slider
              label={t.speed}
              min={0.5}
              max={2}
              step={0.05}
              value={treatment.speed}
              format={(value) => fill(t.speedValue, { value: words.number(value, 2) })}
              onChange={(speed) => change({ speed })}
            />
          )}
        </div>
        <div>
          <Toggle
            label={t.pitch}
            checked={treatment.pitch !== null}
            onChange={(on) => change({ pitch: on ? 0 : null })}
          />
          {treatment.pitch !== null && (
            <Slider
              label={t.halfTones}
              min={-12}
              max={12}
              step={1}
              value={treatment.pitch}
              format={(value) => words.number(value)}
              onChange={(pitch) => change({ pitch })}
            />
          )}
        </div>
        <div>
          <Segmented
            label={t.channels}
            showLabel
            value={treatment.channels}
            onChange={(value) => change({ channels: value as Treatment["channels"] })}
            options={(["keep", "mono", "stereo"] as const).map((value) => ({ value, label: t.channelKinds[value] }))}
          />
        </div>
      </div>
      {treatment.cuts.length > 0 && (
        <Chip>{`${t.removed}: ${words.count(treatment.cuts.length, text.counts.passages)}`}</Chip>
      )}
      <div className="line">
        <Button disabled={sameAs(treatment, nothing)} onClick={onSave}>
          {t.savePreset}
        </Button>
        <Button variant="quiet" onClick={() => change(nothing)}>
          {t.clear}
        </Button>
      </div>
    </Panel>
  );
}

function SaveTreatment({ treatment, onClose }: { treatment: Treatment; onClose: () => void }) {
  const text = useText();
  const t = text.audio;
  const { library, run } = useDesk();
  const [name, setName] = useState("");
  const save = () => void run(() => library.saveTreatment(name, treatment)).then(onClose);
  return (
    <Dialog
      open
      onClose={onClose}
      title={t.savePresetTitle}
      actions={
        <>
          <Button onClick={onClose}>{text.common.cancel}</Button>
          <Button variant="primary" disabled={!name.trim()} onClick={save}>
            {text.common.save}
          </Button>
        </>
      }
    >
      <TextField
        label={t.presetName}
        autoFocus
        maxLength={60}
        value={name}
        onChange={(event) => setName(event.target.value)}
        onKeyDown={(event) => event.key === "Enter" && name.trim() && save()}
      />
    </Dialog>
  );
}
