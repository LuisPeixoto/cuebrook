import {
  Button,
  Checkbox,
  EmptyState,
  fill,
  formatTime,
  PageHeader,
  Panel,
  Segmented,
  Select,
  TextField,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { Plugin } from "../../lib/plugins.ts";
import type { Batch, FileFormat, LayerView, RenderAsk } from "../../lib/library.ts";
import { readPicked } from "../../lib/picked.ts";
import { hrefOf } from "../../lib/router.ts";
import { parseTime } from "../../lib/time.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { usePlugins } from "../../lib/use-plugins.ts";
import { useWords } from "../../lib/words.ts";
import { useSending } from "../Mind.tsx";
import { pickKey } from "./TextEditor.tsx";

const families = {
  subtitles: ["srt", "vtt", "ass", "ssa", "sbv"],
  documents: ["txt", "docx", "pdf"],
  data: ["csv", "xlsx", "json"],
} as const satisfies Record<string, readonly FileFormat[]>;

/** Every language and every format of a file, at once. */
export function Export({ media }: { media: string }) {
  const { value: layers, problem } = useRead(
    (library) => library.readLayers(media),
    `layers ${media}`,
    "library",
    "text",
  );
  const main = useRead((library) => library.mainLayer(media), `main ${media}`, "library").value;
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library").value;
  if (!layers || !file || main === undefined) return <Reading problem={problem} />;
  // Of each language, the version that a person chose.
  const ready = layers.filter(
    (one) => one.kind !== "subtitles" && one.segments > 0 && (one.source ? one.chosen : one.id === main),
  );
  return (
    <Form
      media={media}
      name={file.name}
      duration={file.probe.duration ?? 0}
      layers={ready}
      stream={(file.tracks.find((one) => one.id === file.chosen) ?? file.tracks[0])?.stream}
    />
  );
}

function Form(props: { media: string; name: string; duration: number; layers: LayerView[]; stream?: number }) {
  const { media, name: fileName, duration, layers } = props;
  const text = useText();
  const t = text.exporting;
  const words = useWords();
  const { library, run } = useDesk();
  const picked = readPicked();
  const mine = picked && layers.some((one) => one.id === picked.layer || one.source === picked.layer) ? picked : null;
  const [sounds, setSounds] = useState<ReadonlySet<"mp3" | "wav">>(new Set());
  const [formats, setFormats] = useState<ReadonlySet<FileFormat>>(new Set(["srt", "docx"]));
  const [on, setOn] = useState<ReadonlySet<string>>(
    () => new Set(mine ? [mine.layer] : layers.filter((one) => !one.source).map((one) => one.id)),
  );
  const [both, setBoth] = useState(false);
  const [speakers, setSpeakers] = useState(true);
  const [times, setTimes] = useState(true);
  const [verbatim, setVerbatim] = useState(false);
  const [range, setRange] = useState(mine ? "picked" : "all");
  const [from, setFrom] = useState("00:00:00");
  const [to, setTo] = useState(() => formatTime(Math.ceil(duration / 1000) * 1000));
  const marks = `{${t.marks.project}}_{${t.marks.media}}_{${t.marks.language}}`;
  const [name, setName] = useState(marks);
  const [folders, setFolders] = useState(false);
  const [show, setShow] = useState(true);
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState("");
  const plugins = usePlugins("export");
  const sending = useSending();
  const [start, end] = [parseTime(from), parseTime(to)];
  const badRange = range === "between" && (start === null || end === null || start >= end);
  const languages = layers.filter((one) => on.has(one.id));
  // The marks are written in the language of the interface, and the core knows only its own.
  const core = (Object.keys(t.marks) as (keyof typeof t.marks)[]).reduce(
    (all, mark) => all.replaceAll(`{${t.marks[mark]}}`, `{${mark}}`),
    name,
  );
  const batch: Batch = {
    layers: languages.map((one) => one.id),
    formats: Object.values(families)
      .flat()
      .filter((one) => formats.has(one)),
    name: core,
    folders,
    both,
    times,
    speakers,
    from: range === "between" ? start : null,
    to: range === "between" ? end : null,
    only: range === "picked" ? (mine?.ids ?? []) : [],
    columns: t.columns,
    verbatim,
  };
  const names = useRead(
    async (library) => (batch.layers.length && batch.formats.length ? library.batchNames(batch) : []),
    `names ${JSON.stringify([batch.layers, batch.formats, core, folders])}`,
    "library",
  ).value;
  if (!layers.length) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{t.title}</h1>
        <EmptyState
          title={t.empty}
          actions={
            <Button variant="primary" href={hrefOf({ page: "transcribe" }, { media })}>
              {text.transcribe.title}
            </Button>
          }
        >
          {text.translation.noTextBody}
        </EmptyState>
        <Ready />
      </div>
    );
  }
  const count = batch.layers.length * batch.formats.length + sounds.size;
  const toggle = <T,>(set: ReadonlySet<T>, one: T, value: boolean) => {
    const next = new Set(set);
    if (value) next.add(one);
    else next.delete(one);
    return next;
  };
  const track = props.stream;
  const soundAsk = (container: "mp3" | "wav"): RenderAsk => ({
    media,
    container,
    how: "none",
    languages: [],
    beside: null,
    codec: null,
    height: null,
    rate: null,
    quality: "high",
    bitRate: null,
    hardware: false,
    sound: track === undefined ? [] : [{ stream: track, language: "und", title: "" }],
    name: "{media}",
  });
  const save = async () => {
    setBusy(true);
    const made = await run(() => library.exportBatch(batch, t.choose, show));
    if (made) setSaid(words.count(made, t.done));
    // The sound takes longer, so it goes to the queue, and to the same folder.
    if (made !== null && made !== undefined) {
      for (const container of sounds) await run(() => library.renderVideo(soundAsk(container)));
      if (sounds.size) setSaid([made ? words.count(made, t.done) : "", t.audioQueued].join(" ").trim());
    }
    setBusy(false);
  };
  /** The texts chosen in this page, by a plugin and with its own format. */
  const saveWith = (plugin: Plugin, format: string) => {
    const asks = languages.map((one) => ({
      layer: one.id,
      beside: both ? one.source : null,
      format: "txt" as const,
      times,
      speakers,
      from: batch.from,
      to: batch.to,
      only: batch.only,
      verbatim,
    }));
    const make = async () => {
      const made = await run(() => library.exportWithPlugin(plugin.id, format, asks, text.plugins.chooseFolder));
      if (made) setSaid(fill(text.plugins.made, { names: made.join(", ") }));
    };
    sending.ask([plugins.isAway(plugin) ? { ...plugin, textPrice: null } : undefined], 0, () => void make());
  };
  const copy = () =>
    run(async () => {
      const one = languages[0];
      const all = await library.readText({
        layer: one.id,
        beside: both ? one.source : null,
        format: "txt",
        times,
        speakers,
        only: batch.only,
        verbatim,
      });
      await navigator.clipboard.writeText(all);
      setSaid(t.copied);
    });
  const hintOf = (one: LayerView) => {
    if (!one.source) return t.original;
    if (one.state === "running" || one.state === "waiting") return t.working;
    return fill(t.reviewed, { percent: words.number(Math.floor((one.reviewed * 100) / Math.max(1, one.segments))) });
  };
  return (
    <>
      <PageHeader
        title={t.title}
        description={fileName}
        actions={
          <>
            <span role="status" className="quiet text-small">
              {said}
            </span>
            <Button icon="copy" disabled={!languages.length} onClick={copy}>
              {t.copy}
            </Button>
            <Button variant="primary" icon="up" busy={busy} disabled={!count || badRange} onClick={save}>
              {words.count(count, t.start)}
            </Button>
          </>
        }
      />
      <div className="with-side">
        <div className="stack">
          <div className="families">
            {(Object.keys(families) as (keyof typeof families)[]).map((family) => (
              <Panel key={family} title={t[family]}>
                {families[family].map((one) => (
                  <Checkbox
                    key={one}
                    label={one.toUpperCase()}
                    hint={t.hints[one]}
                    checked={formats.has(one)}
                    onChange={(value) => (setFormats(toggle(formats, one as FileFormat, value)), setSaid(""))}
                  />
                ))}
              </Panel>
            ))}
            {track !== undefined && (
              <Panel title={t.audio}>
                {(["mp3", "wav"] as const).map((one) => (
                  <Checkbox
                    key={one}
                    label={one.toUpperCase()}
                    hint={t.audioHints[one]}
                    checked={sounds.has(one)}
                    onChange={(value) => (setSounds(toggle(sounds, one, value)), setSaid(""))}
                  />
                ))}
              </Panel>
            )}
          </div>
          {plugins.ready.length > 0 && (
            <Panel title={text.nav.plugins}>
              {plugins.ready.flatMap((plugin) =>
                plugin.formats.map((format) => (
                  <div key={`${plugin.id} ${format.id}`} className="line">
                    <span className="two-lines">
                      <strong>{format.name}</strong>
                      <small className="quiet">{plugin.name}</small>
                    </span>
                    <Button
                      icon="up"
                      disabled={!languages.length || badRange}
                      onClick={() => saveWith(plugin, format.id)}
                    >
                      {words.count(languages.length, text.plugins.exportOne)}
                    </Button>
                  </div>
                )),
              )}
              <p className="quiet text-small">{text.plugins.exportHint}</p>
            </Panel>
          )}
          <Panel
            title={t.languages}
            actions={
              <>
                <Button onClick={() => setOn(new Set(layers.map((one) => one.id)))}>{t.all}</Button>
                <Button
                  onClick={() =>
                    setOn(new Set(layers.filter((one) => one.reviewed === one.segments).map((one) => one.id)))
                  }
                >
                  {t.onlyReviewed}
                </Button>
              </>
            }
          >
            <div className="languages">
              {layers.map((one) => (
                <Checkbox
                  key={one.id}
                  label={words.language(one.language)}
                  hint={hintOf(one)}
                  checked={on.has(one.id)}
                  onChange={(value) => (setOn(toggle(on, one.id, value)), setSaid(""))}
                />
              ))}
            </div>
          </Panel>
        </div>
        <div className="stack">
          <Panel title={t.content}>
            <Select
              label={t.text}
              value={both ? "both" : "alone"}
              onChange={(event) => setBoth(event.target.value === "both")}
              options={(["alone", "both"] as const).map((value) => ({ value, label: t.texts[value] }))}
            />
            <Checkbox label={t.speakers} checked={speakers} onChange={setSpeakers} />
            <Checkbox label={t.verbatim} hint={t.verbatimHint} checked={verbatim} onChange={setVerbatim} />
            <Checkbox label={t.times} hint={t.timesHint} checked={times} onChange={setTimes} />
            <Segmented
              label={t.range}
              showLabel
              value={range}
              onChange={setRange}
              options={(mine ? (["all", "picked", "between"] as const) : (["all", "between"] as const)).map(
                (value) => ({
                  value,
                  label: t.ranges[value],
                }),
              )}
            />
            {range === "picked" && mine && (
              <p className="quiet text-small">{words.count(mine.ids.length, t.pickedCount)}</p>
            )}
            {!mine && <p className="quiet text-small">{fill(t.noPicked, { key: pickKey })}</p>}
            {range === "between" && (
              <div className="pair">
                <TextField label={t.from} value={from} onChange={(event) => setFrom(event.target.value)} />
                <TextField
                  label={t.to}
                  value={to}
                  error={badRange ? t.badRange : undefined}
                  onChange={(event) => setTo(event.target.value)}
                />
              </div>
            )}
          </Panel>
          <Panel title={t.files}>
            <TextField
              label={t.name}
              hint={fill(t.nameHint, {
                marks: Object.values(t.marks)
                  .map((mark) => `{${mark}}`)
                  .join(", "),
              })}
              value={name}
              onChange={(event) => setName(event.target.value)}
            />
            <div className="quiet text-small path">
              {names?.slice(0, 2).map((one) => (
                <div key={one}>{one}</div>
              ))}
              {names && names.length > 2 && <div>{words.count(names.length - 2, t.more)}</div>}
            </div>
            <Checkbox label={t.folders} checked={folders} onChange={setFolders} />
            <Checkbox label={t.show} checked={show} onChange={setShow} />
          </Panel>
        </div>
      </div>
      {sending.dialog}
      <Ready />
    </>
  );
}
