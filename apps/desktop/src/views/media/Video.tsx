import {
  Button,
  Checkbox,
  Chip,
  EmptyState,
  fill,
  formatTime,
  IconButton,
  KeyValues,
  Notice,
  PageHeader,
  Panel,
  RadioCards,
  Select,
  TextField,
  Toggle,
} from "@cuebrook/ui";
import { useEffect, useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { How, LayerView, Media, RenderAsk, VideoCodec, VideoSample, VideoView } from "../../lib/library.ts";
import { hrefOf } from "../../lib/router.ts";
import { useSound, useSpot } from "../../lib/sound.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { Film } from "./Film.tsx";

/** The finished video: which subtitles, which tracks, in which format, and one file for each language. */
export function Video({ media }: { media: string }) {
  const text = useText();
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library").value;
  const layers = useRead((library) => library.readLayers(media), `layers ${media}`, "library", "text").value;
  const main = useRead((library) => library.mainLayer(media), `main ${media}`, "library").value;
  const hasVideo = !!file?.probe.video;
  const view = useRead(async (library) => (hasVideo ? library.readVideo(media) : null), `video ${media} ${hasVideo}`);
  if (!file || !layers || main === undefined || view.value === undefined) return <Reading problem={view.problem} />;
  if (!view.value) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{text.video.title}</h1>
        <EmptyState
          title={text.video.noPicture}
          actions={<Button href={hrefOf({ page: "media", media, step: "export" })}>{text.steps.export}</Button>}
        >
          {text.video.noPictureBody}
        </EmptyState>
        <Ready />
      </div>
    );
  }
  const texts = layers.filter(
    (one) => one.kind !== "subtitles" && one.segments > 0 && (one.source ? one.chosen : one.id === main),
  );
  return <Page file={file} view={view.value} texts={texts} onAgain={view.again} />;
}

const heights = [2160, 1440, 1080, 720, 480];
const rates: [number, number][] = [
  [24, 1],
  [25, 1],
  [30, 1],
  [50, 1],
  [60, 1],
];

function Page(props: { file: Media; view: VideoView; texts: LayerView[]; onAgain: () => void }) {
  const { file, view, texts, onAgain } = props;
  const text = useText();
  const t = text.video;
  const words = useWords();
  const { library, run } = useDesk();
  const original = texts.find((one) => !one.source);
  const translated = texts.filter((one) => one.source);
  const [how, setHow] = useState<How>(texts.length ? "burned" : "none");
  const [on, setOn] = useState<ReadonlySet<string>>(() => new Set([(translated[0] ?? original)?.id ?? ""]));
  const [container, setContainer] = useState<"mp4" | "mkv">("mp4");
  const [codec, setCodec] = useState<VideoCodec | "copy">("copy");
  const [height, setHeight] = useState("");
  const [rate, setRate] = useState("");
  const [quality, setQuality] = useState<RenderAsk["quality"]>("high");
  const [bits, setBits] = useState("");
  const [hardware, setHardware] = useState(true);
  const [sounds, setSounds] = useState<ReadonlySet<string>>(() => new Set([`stream ${mainStream(file)}`]));
  const marks = text.exporting.marks;
  const [name, setName] = useState(`{${marks.media}}_{${marks.language}}`);
  const [sample, setSample] = useState<(VideoSample & { turn: number }) | null>(null);
  /** The system does not play what was made. The file is right, and only cannot be watched here. */
  const [unplayable, setUnplayable] = useState(() => !library.playsFilms());
  const [busy, setBusy] = useState<"sample" | "all" | null>(null);
  const [said, setSaid] = useState("");
  const burned = how === "burned" || how === "bilingual";
  const chosen = (how === "bilingual" ? translated : texts).filter((one) => on.has(one.id));
  const shown = chosen[0] ?? (how === "bilingual" ? translated[0] : texts[0]);
  const cues = useRead(
    async (library) => {
      if (!shown) return null;
      const states = await library.captionStates(file.id);
      const layer = states.find((one) => one.text === shown.id)?.layer ?? (await library.makeCaptions(shown.id, null));
      return library.readCaptions(layer);
    },
    `cues ${shown?.id}`,
    "text",
  ).value;
  const sound = useSound(file.id);
  const at = useSpot(sound, (spot) => spot.at);
  const playing = useSpot(sound, (spot) => spot.playing);
  // The preview begins where someone speaks, and not in the dark of the first picture.
  const first = cues?.cues[0];
  useEffect(() => {
    if (first && sound.now().at === 0) sound.seek(first.from + Math.min(600, (first.to - first.from) / 2));
  }, [first, sound]);
  const move = (step: number) => {
    const list = cues?.cues ?? [];
    const now = list.findLastIndex((one) => one.from <= at);
    const next = list[Math.min(list.length - 1, Math.max(0, now + step))];
    if (next) sound.seek(next.from + Math.min(600, (next.to - next.from) / 2));
  };

  // Drawing over the picture, or changing its size, is writing it again.
  const needs = burned || !!height || !!rate || codec !== "copy" || (container === "mp4" && !view.copiesMp4);
  const has = (one: VideoCodec) => view.encoders.some((item) => item.codec === one);
  const used: VideoCodec = codec !== "copy" ? codec : view.hdr && has("hevc") ? "hevc" : has("h264") ? "h264" : "av1";
  const card = view.encoders.find((one) => one.codec === used && one.hardware);
  const streams = file.tracks.map((track) => ({
    id: `stream ${track.stream}`,
    name:
      track.title ||
      (file.tracks.length > 1 ? fill(t.track, { number: file.tracks.indexOf(track) + 1 }) : t.originalSound),
    detail: track.language ? words.language(track.language) : "",
    ask: { stream: track.stream, language: track.language ?? original?.language ?? "und" },
  }));
  const extras = view.extras.map((extra, index) => ({
    id: `extra ${index}`,
    name: extra.name,
    detail: words.duration(extra.duration),
    ask: { extra: index, language: shown?.language ?? "und" },
  }));
  // A dubbing is of a translation that is in use, and has its name.
  const dubs = translated
    .filter((one) => view.dubs.includes(one.id))
    .map((one) => ({
      id: `dub ${one.id}`,
      name: fill(text.dubbing.inVideoTrack, { language: words.language(one.language) }),
      detail: text.dubbing.synthetic,
      ask: { dub: one.id, language: one.language },
    }));
  const tracks = [...streams, ...dubs, ...extras];
  const core = (Object.keys(marks) as (keyof typeof marks)[]).reduce(
    (all, mark) => all.replaceAll(`{${marks[mark]}}`, `{${mark}}`),
    name,
  );
  const ask: RenderAsk = {
    media: file.id,
    container,
    how,
    languages: how === "none" ? [] : chosen.map((one) => ({ text: one.id, title: words.language(one.language) })),
    beside: how === "bilingual" ? (original?.id ?? null) : null,
    codec: needs ? used : null,
    height: height ? Number(height) : null,
    rate: rate ? (rate.split("/").map(Number) as [number, number]) : null,
    quality,
    bitRate: Number(bits.replace(",", ".")) > 0 ? Math.round(Number(bits.replace(",", ".")) * 1e6) : null,
    hardware,
    sound: tracks.filter((one) => sounds.has(one.id)).map((one) => ({ ...one.ask, title: one.name })),
    name: core,
  };
  const files = burned ? chosen.length : 1;
  const missing = how !== "none" && !chosen.length;
  const seconds = (file.probe.duration ?? 0) / 1000;
  // Before a piece is made there is no measure of this computer, and nothing is invented.
  const size = sample ? (sample.bitRate / 8) * seconds : needs ? null : file.size;
  const change =
    <T,>(set: (value: T) => void) =>
    (value: T) => {
      set(value);
      setSample(null);
      setSaid("");
    };
  const toggle = (set: ReadonlySet<string>, id: string, value: boolean) => {
    const next = new Set(set);
    if (value) next.add(id);
    else next.delete(id);
    return next;
  };
  const watch = async () => {
    setBusy("sample");
    const made = await run(() => library.renderSample(ask, at));
    if (made) {
      setUnplayable(!library.playsFilms());
      setSample({ ...made, turn: Date.now() });
    }
    setBusy(null);
  };
  const start = async () => {
    if (!view.folder) {
      if (!(await run(() => library.chooseVideoFolder(t.folder)))) return;
      onAgain();
    }
    setBusy("all");
    const tasks = await run(() => library.renderVideo(ask));
    setBusy(null);
    if (tasks) setSaid(words.count(tasks.length, t.queued));
  };
  const address = sample && !unplayable && library.sampleAddress(sample.turn);
  const [across, down] = [view.width, view.height];
  return (
    <>
      <PageHeader
        title={t.title}
        description={fill(t.about, {
          name: file.name,
          size: `${across} × ${down}`,
          rate: words.number(view.rate[0] / view.rate[1], 2),
        })}
        actions={
          <>
            <span role="status" className="quiet text-small">
              {said && (
                <>
                  {said} <a href={hrefOf({ page: "tasks" })}>{text.nav.tasks}</a>
                </>
              )}
            </span>
            <Button icon="eye" busy={busy === "sample"} disabled={missing} onClick={watch}>
              {busy === "sample" ? t.making : t.sample}
            </Button>
            <Button variant="primary" busy={busy === "all"} disabled={missing} onClick={start}>
              {t.queue}
            </Button>
          </>
        }
      />
      <div className="with-side">
        <div className="stack">
          {sample && unplayable && (
            <Notice tone="warning" title={t.unplayable}>
              {library.playsFilms() ? t.unplayableBody : t.unplayablePackage}
            </Notice>
          )}
          {address ? (
            <video
              className="ready-film"
              src={address}
              controls
              autoPlay={false}
              aria-label={t.sample}
              onError={() => setUnplayable(true)}
              onLoadedMetadata={(event) => event.currentTarget.videoWidth === 0 && setUnplayable(true)}
            />
          ) : (
            <Film
              media={file}
              sound={sound}
              overlay={
                burned && cues
                  ? { layer: cues.layer.id, beside: ask.beside, version: `${cues.undo} ${JSON.stringify(cues.style)}` }
                  : undefined
              }
            />
          )}
          <div className="line">
            {address ? (
              <Button onClick={() => setSample(null)}>{t.backToPreview}</Button>
            ) : (
              <span className="cb-row">
                <IconButton icon="prev" label={text.shortcuts.actions.previous} onClick={() => move(-1)} />
                <IconButton
                  icon={playing ? "pause" : "play"}
                  label={text.shortcuts.actions.playPause}
                  filled
                  onClick={() => sound.toggle()}
                />
                <IconButton icon="next" label={text.shortcuts.actions.next} onClick={() => move(1)} />
                <strong className="numbers">{formatTime(at, true)}</strong>
              </span>
            )}
            <Chip tone="positive">{address ? t.isReady : t.same}</Chip>
          </div>
          <Panel
            title={t.tracks}
            actions={
              <Button
                icon="plus"
                onClick={async () => {
                  if (await run(() => library.chooseSound(file.id, t.addTrack))) onAgain();
                }}
              >
                {t.addTrack}
              </Button>
            }
          >
            <div className="settings-pair">
              <fieldset className="tracks">
                <legend>{t.pictureAndSound}</legend>
                <Checkbox
                  label={t.originalPicture}
                  hint={needs ? t.again : t.asItIs}
                  checked
                  disabled
                  onChange={() => {}}
                />
                {tracks.map((one) => (
                  <Checkbox
                    key={one.id}
                    label={one.name}
                    hint={one.detail}
                    checked={sounds.has(one.id)}
                    onChange={(value) => change(setSounds)(toggle(sounds, one.id, value))}
                  />
                ))}
              </fieldset>
              <fieldset className="tracks">
                <legend>{burned ? t.versions : t.softTracks}</legend>
                {how === "none" && <p className="quiet text-small">{t.noSubtitles}</p>}
                {how !== "none" &&
                  (how === "bilingual" ? translated : texts).map((one) => (
                    <Checkbox
                      key={one.id}
                      label={words.language(one.language)}
                      hint={
                        one.source
                          ? fill(text.exporting.reviewed, {
                              percent: words.number(Math.floor((one.reviewed * 100) / Math.max(1, one.segments))),
                            })
                          : text.exporting.original
                      }
                      checked={on.has(one.id)}
                      onChange={(value) => change(setOn)(toggle(on, one.id, value))}
                    />
                  ))}
                {burned && <p className="quiet text-small">{t.versionsHint}</p>}
              </fieldset>
            </div>
          </Panel>
        </div>
        <div className="stack">
          <Panel title={t.how}>
            <RadioCards
              label={t.how}
              hideLabel
              value={how}
              onChange={(value) => change(setHow)(value as How)}
              options={(["soft", "burned", "bilingual", "none"] as const)
                .filter(
                  (value) =>
                    value === "none" ||
                    (value === "bilingual" ? !!original && translated.length > 0 : texts.length > 0),
                )
                .map((value) => ({ value, label: t.hows[value], hint: t.howHints[value] }))}
            />
            {burned && shown && (
              <a href={hrefOf({ page: "media", media: file.id, step: "style" }, { language: shown.language })}>
                {t.changeStyle}
              </a>
            )}
          </Panel>
          <Panel title={text.steps.video}>
            <div className="pair">
              <Select
                label={t.format}
                value={container}
                onChange={(event) => change(setContainer)(event.target.value as "mp4")}
                options={["mp4", "mkv"].map((value) => ({ value, label: value.toUpperCase() }))}
              />
              <Select
                label={t.codec}
                value={needs ? used : "copy"}
                onChange={(event) => change(setCodec)(event.target.value as VideoCodec)}
                options={[
                  ...(needs && codec === "copy" && !burned ? [] : burned ? [] : [{ value: "copy", label: t.copy }]),
                  ...(["h264", "hevc", "av1"] as const).filter(has).map((value) => ({ value, label: t.codecs[value] })),
                ]}
              />
              <Select
                label={t.resolution}
                value={height}
                onChange={(event) => change(setHeight)(event.target.value)}
                options={[
                  { value: "", label: fill(t.asOriginal, { value: `${across} × ${down}` }) },
                  ...heights
                    .filter((value) => value < down)
                    .map((value) => ({
                      value: String(value),
                      label: `${Math.round((across * value) / down / 2) * 2} × ${value}`,
                    })),
                ]}
              />
              <Select
                label={t.rate}
                value={rate}
                onChange={(event) => change(setRate)(event.target.value)}
                options={[
                  { value: "", label: fill(t.asOriginal, { value: words.number(view.rate[0] / view.rate[1], 2) }) },
                  ...rates.map(([up, under]) => ({ value: `${up}/${under}`, label: words.number(up / under) })),
                ]}
              />
              <Select
                label={t.quality}
                value={quality}
                disabled={!needs}
                onChange={(event) => change(setQuality)(event.target.value as "high")}
                options={(["high", "medium", "low"] as const).map((value) => ({ value, label: t.qualities[value] }))}
              />
              <TextField
                label={t.bits}
                placeholder={t.automatic}
                inputMode="decimal"
                disabled={!needs}
                value={bits}
                onChange={(event) => change(setBits)(event.target.value)}
              />
            </div>
            <Toggle
              label={t.hardware}
              hint={card ? fill(t.hardwareHint, { name: card.name }) : t.noHardware}
              checked={hardware && !!card}
              disabled={!card || !needs}
              onChange={change(setHardware)}
            />
            {view.hdr && used === "h264" && needs && (
              <Notice tone="warning" title={t.hdr}>
                {t.hdrBody}
              </Notice>
            )}
            <KeyValues
              items={[
                { label: t.size, value: size === null ? t.afterSample : words.size(size) },
                {
                  label: t.time,
                  value: sample ? words.duration(sample.pace * seconds) : needs ? t.afterSample : t.seconds,
                },
              ]}
            />
          </Panel>
          <Panel title={text.exporting.files}>
            <TextField label={text.exporting.name} value={name} onChange={(event) => setName(event.target.value)} />
            <div className="line">
              <span className="path quiet text-small">{view.folder ?? t.noFolder}</span>
              <Button
                icon="folder"
                onClick={async () => {
                  if (await run(() => library.chooseVideoFolder(t.folder))) onAgain();
                }}
              >
                {text.backup.chooseFolder}
              </Button>
            </div>
            {view.free !== null && size !== null && size * files > view.free && (
              <Notice tone="negative" title={text.failures["disk-full"]}>
                {fill(t.free, { size: words.size(view.free) })}
              </Notice>
            )}
            <Button variant="strong" full busy={busy === "all"} disabled={missing} onClick={start}>
              {words.count(files, t.make)}
            </Button>
            <p className="quiet text-small">{t.untouched}</p>
          </Panel>
        </div>
      </div>
      <Ready />
    </>
  );
}

const mainStream = (file: Media) => (file.tracks.find((one) => one.id === file.chosen) ?? file.tracks[0])?.stream;
