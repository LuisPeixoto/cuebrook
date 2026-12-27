import {
  Button,
  Dialog,
  fill,
  formatTime,
  IconButton,
  PageHeader,
  Panel,
  Progress,
  TextField,
  useUiText,
  Waveform,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { ExportAsk, Linked, Speaker } from "../lib/library.ts";
import { go, hrefOf } from "../lib/router.ts";
import { useSound, useSpot } from "../lib/sound.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";
import { Ask } from "./media/Analysis.tsx";
import { useModelNames } from "./Tasks.tsx";

/** What is left of a live session: the text can be used at once, and a better one may be on its way. */
export function LiveEnd({ media }: { media: string }) {
  const text = useText();
  const t = text.live;
  const ui = useUiText();
  const words = useWords();
  const nameOf = useModelNames();
  const { library, run, live } = useDesk();
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library");
  const people = useRead((library) => library.readSpeakers(media), `speakers ${media}`, "library").value ?? [];
  const main = useRead((library) => library.mainLayer(media), `main ${media}`, "library", "tasks").value;
  const tasks = useRead((library) => library.readTasks(), "tasks", "tasks").value;
  const duration = file.value?.probe.duration ?? 1;
  const wave = useRead(
    (library) => library.readWaveform(media, 0, duration, 200),
    `end ${media} ${duration}`,
    "library",
  );
  const sound = useSound(media);
  const at = useSpot(sound, (spot) => spot.at);
  const playing = useSpot(sound, (spot) => spot.playing);
  const analysis = useRead((library) => library.readAnalysis(media), `analysis ${media}`, "text", "tasks").value;
  const [asking, setAsking] = useState(false);
  const [erasing, setErasing] = useState(false);
  const [copied, setCopied] = useState(false);
  if (!file.value) return <Reading problem={file.problem} />;
  const task = tasks?.find((one) => one.kind === "transcribe" && one.media === media);
  const running = task && ["waiting", "running"].includes(task.state) ? task : undefined;
  const going = running && live.tasks[running.id];
  const ask = (format: ExportAsk["format"]): ExportAsk => ({
    layer: main!,
    format,
    speakers: people.length > 0,
    times: false,
    beside: null,
  });
  const copy = async () => {
    const said = await run(() => library.readText(ask("txt")));
    if (said === undefined) return;
    await navigator.clipboard.writeText(said);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };
  return (
    <>
      <PageHeader
        title={file.value.name}
        description={fill(t.ended, { length: words.duration(duration) })}
        actions={
          <>
            <Button variant="danger" icon="trash" onClick={() => setErasing(true)}>
              {t.erase}
            </Button>
            <Button variant="primary" icon="edit" href={hrefOf({ page: "media", media, step: "transcript" })}>
              {t.edit}
            </Button>
          </>
        }
      />
      <div className="with-side">
        <div className="stack">
          {task && (
            <Panel title={running ? t.better : t.betterDone}>
              {running ? (
                <Progress
                  label={nameOf(running)}
                  value={going ? (going.done / going.total) * 100 : 0}
                  hint={t.betterHint}
                />
              ) : (
                <p>{task.state === "done" ? t.betterThere : text.task.states[task.state]}</p>
              )}
            </Panel>
          )}
          {analysis && (
            <Panel title={text.analysis.minutes}>
              {analysis.minutes ? (
                <>
                  <h3 className="text-strong">{text.analysis.decisions}</h3>
                  <Sentences media={media} list={analysis.minutes.decisions} none={text.analysis.noDecisions} />
                  <h3 className="text-strong">{text.analysis.next}</h3>
                  <Sentences media={media} list={analysis.minutes.next} none={text.analysis.noNext} />
                  <a href={hrefOf({ page: "media", media, step: "analysis" }, { tab: "minutes" })}>
                    {text.analysis.title}
                  </a>
                </>
              ) : (
                <div className="line">
                  <span className="quiet">{text.analysis.minutesHint}</span>
                  <Button
                    icon="spark"
                    disabled={tasks?.some(
                      (one) =>
                        one.kind === "study" &&
                        one.media === media &&
                        !["done", "failed", "cancelled"].includes(one.state),
                    )}
                    onClick={() => setAsking(true)}
                  >
                    {text.analysis.makeMinutes}
                  </Button>
                </div>
              )}
            </Panel>
          )}
          <Panel title={text.steps.audio}>
            <Waveform
              label={text.steps.audio}
              peaks={wave.value?.length ? wave.value.map(([low, high]) => Math.max(-low, high) / 127) : [0]}
              position={at / duration}
              duration={duration / 1000}
              height={80}
              onSeek={(place) => sound.seek(place * duration)}
            />
            <span className="cb-row">
              <IconButton
                icon={playing ? "pause" : "play"}
                label={playing ? ui.pause : ui.play}
                filled
                onClick={() => sound.toggle()}
              />
              {fill(text.audio.of, { at: formatTime(at), total: formatTime(duration) })}
            </span>
          </Panel>
        </div>
        <div className="stack">
          {people.length > 0 && (
            <Panel title={text.steps.speakers}>
              {people.map((one, index) => (
                <PersonName
                  key={one.id}
                  one={one}
                  label={`${t.names.person} ${index + 1}`}
                  onSave={(name) => run(() => library.saveSpeaker(media, { ...one, name }))}
                />
              ))}
            </Panel>
          )}
          {main && (
            <Panel title={t.exportNow}>
              <span className="cb-row">
                {(["txt", "docx", "srt"] as const).map((format) => (
                  <Button
                    key={format}
                    onClick={() => run(() => library.exportText(ask(format), file.value!.name, text.steps.export))}
                  >
                    {format.toUpperCase()}
                  </Button>
                ))}
              </span>
              <Button icon="copy" full onClick={() => void copy()}>
                {copied ? t.copied : t.copy}
              </Button>
              <a href={hrefOf({ page: "media", media, step: "export" })}>{t.moreFormats}</a>
            </Panel>
          )}
        </div>
      </div>
      {asking && analysis && <Ask view={analysis} parts={["minutes"]} onClose={() => setAsking(false)} />}
      {erasing && (
        <Dialog
          open
          onClose={() => setErasing(false)}
          title={t.eraseTitle}
          actions={
            <>
              <Button onClick={() => setErasing(false)}>{text.common.cancel}</Button>
              <Button
                variant="danger"
                onClick={() =>
                  void run(async () => (await library.eraseRecording(media), true)).then((done) => {
                    setErasing(false);
                    if (done) go({ page: "live" });
                  })
                }
              >
                {t.erase}
              </Button>
            </>
          }
        >
          <p>{t.eraseBody}</p>
        </Dialog>
      )}
      <Ready />
    </>
  );
}

function Sentences({ media, list, none }: { media: string; list: Linked[]; none: string }) {
  if (!list.length) return <p className="quiet">{none}</p>;
  return (
    <ul className="plain-list">
      {list.map((one) => (
        <li key={`${one.segment} ${one.text}`}>
          {one.text}{" "}
          <a href={hrefOf({ page: "media", media, step: "transcript" }, { at: String(one.from) })}>
            {formatTime(one.from)}
          </a>
        </li>
      ))}
    </ul>
  );
}

function PersonName({ one, label, onSave }: { one: Speaker; label: string; onSave: (name: string) => unknown }) {
  const [name, setName] = useState(one.name);
  return (
    <TextField
      label={label}
      value={name}
      maxLength={120}
      onChange={(event) => setName(event.target.value)}
      onBlur={() => (name.trim() ? name.trim() !== one.name && onSave(name.trim()) : setName(one.name))}
      onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
    />
  );
}
