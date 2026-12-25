import {
  Button,
  Checkbox,
  Chip,
  fill,
  formatTime,
  KeyValues,
  Notice,
  PageHeader,
  Panel,
  Progress,
  Segmented,
  Waveform,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready, sentenceOf } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Passage, Task, TextFormat } from "../lib/library.ts";
import { hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";
import { Resources } from "./Resources.tsx";
import { taskTones, useModelNames, useShare } from "./Tasks.tsx";

export function Transcript({ id }: { id: string }) {
  const text = useText();
  const t = text.task;
  const words = useWords();
  const { library, run, live } = useDesk();
  const share = useShare();
  const nameOf = useModelNames();
  const { value, problem } = useRead((library) => library.readTranscript(id), id, "tasks", "passage", "library");
  if (!value) return <Reading problem={problem} />;

  const { task, passages } = value;
  const now = live.tasks[id];
  const moving = task.state === "running" || task.state === "waiting" || task.state === "paused";
  const percent = share(task);
  const speed = task.state === "running" ? now?.speed : null;
  const doubts = passages.some((passage) => passage.doubt);
  const button = (label: string, work: () => Promise<void>, variant?: "danger" | "primary") => (
    <Button variant={variant} onClick={() => run(work)}>
      {label}
    </Button>
  );
  return (
    <>
      <PageHeader
        title={task.state === "running" ? fill(t.transcribing, { name: task.name }) : task.name}
        description={`${task.projectName}, ${nameOf(task.model)}`}
        actions={
          <>
            <Button icon="folder" href={hrefOf({ page: "project", project: task.project })}>
              {t.toProject}
            </Button>
            {(task.state === "running" || task.state === "waiting") && button(t.pause, () => library.pauseTask(id))}
            {task.state === "paused" && button(t.resume, () => library.resumeTask(id), "primary")}
            {moving && button(t.cancel, () => library.cancelTask(id), "danger")}
            {(task.state === "failed" || task.state === "cancelled") &&
              button(t.retry, () => library.retryTask(id), "primary")}
          </>
        }
      />
      {task.state === "failed" && (
        <Notice tone="negative" title={t.states.failed}>
          {sentenceOf({ code: task.problem ?? "unexpected" }, text.failures)}
        </Notice>
      )}
      {moving && (
        <Panel>
          <div className="big-progress">
            <strong className="text-display">{words.number(percent)}%</strong>
            <div>
              <p>
                <strong>
                  {fill(t.done, {
                    done: words.duration((task.duration * percent) / 100),
                    total: words.duration(task.duration),
                  })}
                </strong>
              </p>
              <p className="quiet">
                {speed
                  ? fill(t.left, {
                      time: words.duration((now!.total - now!.done) / speed),
                      speed: words.number(speed, 1),
                    })
                  : task.state === "running"
                    ? t.measuring
                    : t.states[task.state]}
              </p>
            </div>
            <Chip tone="positive">{t.saved}</Chip>
          </div>
          <Progress label={task.name} hideLabel size="lg" value={percent} />
          <Sound task={task} share={percent / 100} />
        </Panel>
      )}
      <div className="with-side">
        <Panel title={moving ? t.text : t.transcript}>
          {passages.length ? (
            <Passages passages={passages} />
          ) : (
            <p className="quiet">{task.state === "done" ? t.noSpeech : t.empty}</p>
          )}
          {doubts && <p className="quiet text-small">{t.doubtsHint}</p>}
        </Panel>
        <div className="stack">
          {passages.length > 0 && <Export task={task} />}
          <Panel title={t.about}>
            <KeyValues
              items={[
                { label: t.model, value: nameOf(task.model) },
                { label: t.language, value: task.language ? words.language(task.language) : t.unknownLanguage },
                { label: text.transcribe.duration, value: words.duration(task.duration) },
                { label: text.tasks.state, value: <Chip tone={taskTones[task.state]}>{t.states[task.state]}</Chip> },
              ]}
            />
          </Panel>
          {task.state === "running" && <Resources />}
        </div>
      </div>
      <Ready />
    </>
  );
}

/** The whole sound, with what was already heard in colour. */
function Sound({ task, share }: { task: Task; share: number }) {
  const t = useText().project;
  const wave = useRead((library) => library.readWaveform(task.media, 0, task.duration, 300), task.media).value;
  if (!wave?.length) return null;
  return (
    <Waveform
      label={fill(t.waveform, { name: task.name })}
      peaks={wave.map(([low, high]) => Math.max(-low, high) / 127)}
      position={share}
      duration={task.duration / 1000}
    />
  );
}

function Passages({ passages }: { passages: Passage[] }) {
  const t = useText().task;
  return (
    <ol className="passages">
      {passages.map((passage, index) => (
        <li key={`${passage.from} ${index}`}>
          <time className="quiet">{formatTime(passage.from)}</time>
          <p className="text-transcript">{passage.text.trim()}</p>
          {passage.doubt && (
            <Chip tone={passage.doubt === "repeated" ? "negative" : "warning"}>{t.doubts[passage.doubt]}</Chip>
          )}
        </li>
      ))}
    </ol>
  );
}

const formats = ["txt", "srt", "vtt"] as const;

function Export({ task }: { task: Task }) {
  const t = useText().task;
  const { library, run } = useDesk();
  const [format, setFormat] = useState<TextFormat>("txt");
  const [times, setTimes] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const copy = () =>
    run(async () => {
      await navigator.clipboard.writeText(await library.readText(task.id, format, times));
      setSaid(t.copied);
    });
  const save = () =>
    run(async () => {
      setSaid((await library.exportText(task.id, format, times, t.save)) ? t.exported : null);
    });
  return (
    <Panel title={t.export}>
      <Segmented
        label={t.format}
        showLabel
        value={format}
        onChange={(value) => {
          setFormat(value as TextFormat);
          setSaid(null);
        }}
        options={formats.map((value) => ({ value, label: value.toUpperCase() }))}
      />
      {format === "txt" && <Checkbox label={t.times} checked={times} onChange={setTimes} />}
      <div className="cb-row">
        <Button variant="strong" icon="down" onClick={save}>
          {t.save}
        </Button>
        <Button icon="copy" onClick={copy}>
          {t.copy}
        </Button>
      </div>
      <p role="status" className="quiet text-small">
        {said}
      </p>
    </Panel>
  );
}
