import {
  Button,
  Chip,
  DataTable,
  EmptyState,
  fill,
  MenuButton,
  Notice,
  PageHeader,
  Panel,
  Progress,
  type Column,
  type MenuItem,
} from "@cuebrook/ui";
import { Reading, Ready, sentenceOf } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Task } from "../lib/library.ts";
import { fileName, modelOf } from "../lib/plugins.ts";
import { hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";
import { Resources } from "./Resources.tsx";

export const taskTones = {
  waiting: "neutral",
  running: "info",
  paused: "warning",
  done: "positive",
  failed: "negative",
  cancelled: "neutral",
} as const;

/** How far a task is, from 0 to 100, with what is saved when nothing newer is known. */
export function useShare() {
  const { live } = useDesk();
  return (task: Task) => {
    if (task.state === "done") return 100;
    const done = Math.max(task.saved, task.state === "running" ? (live.tasks[task.id]?.done ?? 0) : 0);
    return task.duration ? Math.min(99, (done / task.duration) * 100) : 0;
  };
}

/** The name of what heard or wrote a text: a model of this computer, or a service by its id. */
export function useEngineName() {
  const text = useText();
  const models = useRead((library) => library.readModels(), "models", "models").value;
  const providers = useRead((library) => library.readProviders(), "providers").value;
  const plugins = useRead((library) => library.readPlugins(), "plugins", "models").value;
  return (id: string) => {
    const plugin = plugins?.find((one) => modelOf(one) === id);
    if (plugin) return plugin.name;
    const service = providers?.find((one) => one.id === id);
    if (service) return service.name || text.providers.compatible;
    return models?.models.find((model) => model.id === id)?.name ?? fileName(id);
  };
}

/** What did a task: a model by its name, or the service that got the sound or the text. */
export function useModelNames() {
  const nameOf = useEngineName();
  return (task: Task) =>
    task.service ? [nameOf(task.service), task.model].filter(Boolean).join(", ") : nameOf(task.model);
}

/** Where a task shows what it made. */
export const taskHref = (task: Task) =>
  task.kind === "review"
    ? hrefOf({ page: "media", media: task.media, step: "review" }, task.layer ? { layer: task.layer } : {})
    : task.kind === "study"
      ? hrefOf({ page: "media", media: task.media, step: "analysis" })
      : task.kind === "index"
        ? hrefOf({ page: "library" })
        : task.kind === "cross"
          ? hrefOf({ page: "media", media: task.media, step: "compare" })
          : task.kind === "render"
            ? hrefOf({ page: "media", media: task.media, step: "video" })
            : task.kind === "dub"
              ? hrefOf({ page: "media", media: task.media, step: "dubbing" })
              : task.kind === "sound"
                ? hrefOf({ page: "media", media: task.media, step: "audio" })
                : task.kind === "voices"
                  ? hrefOf({ page: "media", media: task.media, step: "speakers" })
                  : task.kind === "rehear"
                    ? hrefOf({ page: "media", media: task.media, step: "transcript" })
                    : task.kind === "translate" && task.layer
                      ? hrefOf({ page: "media", media: task.media, step: "translation" }, { layer: task.layer })
                      : hrefOf({ page: "task", task: task.id });

/** What a task does, in words. A transcription is what most of them are, and says nothing more. */
export function useTaskKind() {
  const text = useText();
  const words = useWords();
  return (task: Task) => {
    const language = task.language ? words.language(task.language) : "";
    if (task.kind === "translate") return fill(text.task.translationTo, { language });
    if (task.kind === "render") return language ? fill(text.task.renderIn, { language }) : text.task.render;
    if (task.kind === "review" || task.kind === "study" || task.kind === "index" || task.kind === "cross")
      return text.task[task.kind];
    if (task.kind === "voices") return text.task.voices;
    if (task.kind === "sound") return text.task.sound;
    if (task.kind === "dub") return text.task.dub;
    return task.kind === "rehear" ? text.task.rehear : "";
  };
}

export function Tasks() {
  const text = useText();
  const t = text.tasks;
  const words = useWords();
  const { library, run, live } = useDesk();
  const share = useShare();
  const nameOf = useModelNames();
  const kindOf = useTaskKind();
  const { value, problem } = useRead((library) => library.readTasks(), "tasks", "tasks", "library");
  const stateName = (task: Task) =>
    task.state !== "running"
      ? text.task.states[task.state]
      : ["review", "study", "index", "cross"].includes(task.kind)
        ? text.task.reading
        : task.kind === "translate"
          ? text.task.translating
          : task.kind === "render"
            ? text.task.rendering
            : task.kind === "dub"
              ? text.task.dubbing
              : task.kind === "sound"
                ? text.task.treating
                : task.kind === "voices"
                  ? text.task.listening
                  : text.task.states.running;
  if (!value) return <Reading problem={problem} />;

  const shown = value.filter((task) => !task.hidden);
  const of = (...states: Task["state"][]) => shown.filter((task) => states.includes(task.state));
  const [running, waiting, failed, finished] = [
    of("running"),
    of("waiting", "paused"),
    of("failed"),
    of("done", "cancelled").reverse(),
  ];
  const start = (
    <Button variant="primary" icon="plus" href={hrefOf({ page: "transcribe" })}>
      {text.transcribe.title}
    </Button>
  );
  if (!shown.length) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{text.nav.tasks}</h1>
        <EmptyState title={t.empty} actions={start}>
          {t.emptyBody}
        </EmptyState>
        <Ready />
      </div>
    );
  }
  const items = (task: Task): MenuItem[] => {
    const lists: Record<Task["state"], string[]> = {
      running: ["pause", "cancel"],
      waiting: ["first", "pause", "cancel"],
      paused: ["resume", "cancel"],
      failed: ["retry"],
      cancelled: ["retry"],
      done: [],
    };
    const { pause, resume, cancel, retry } = text.task;
    const labels: Record<string, string> = { pause, resume, cancel, retry, first: t.first };
    return [
      { id: "open", label: t.open },
      ...lists[task.state].map((id) => ({ id, label: labels[id], danger: id === "cancel" })),
    ];
  };
  const pick = (task: Task, id: string) => {
    const highest = Math.max(...shown.map((one) => one.priority));
    if (id === "open") location.hash = taskHref(task);
    if (id === "pause") void run(() => library.pauseTask(task.id));
    if (id === "resume") void run(() => library.resumeTask(task.id));
    if (id === "cancel") void run(() => library.cancelTask(task.id));
    if (id === "retry") void run(() => library.retryTask(task.id));
    if (id === "first") void run(() => library.prioritizeTask(task.id, highest + 1));
  };
  const progress = (task: Task) => {
    if (task.state === "done") return words.when(task.finished ?? task.created);
    const now = live.tasks[task.id];
    const left = task.state === "running" && now?.speed ? (now.total - now.done) / now.speed : null;
    const percent = `${words.number(share(task))}%`;
    const more = left ? words.duration(left) : task.saved ? fill(t.savedOf, { saved: words.duration(task.saved) }) : "";
    return (
      <Progress
        size="sm"
        hideLabel
        label={task.name}
        value={share(task)}
        tone={task.state === "running" ? "accent" : "warning"}
        hint={[percent, more].filter(Boolean).join(", ")}
      />
    );
  };
  const columns: Column<Task>[] = [
    {
      id: "task",
      label: t.task,
      width: 46,
      render: (task) => (
        <span className="stacked">
          <a href={taskHref(task)}>{task.name}</a>
          <small className="quiet">
            {task.interrupted
              ? t.interrupted
              : [kindOf(task), task.projectName, nameOf(task)].filter(Boolean).join(", ")}
          </small>
        </span>
      ),
    },
    { id: "progress", label: t.progress, width: 28, render: progress },
    {
      id: "state",
      label: t.state,
      width: 17,
      render: (task) => <Chip tone={taskTones[task.state]}>{stateName(task)}</Chip>,
    },
    {
      id: "actions",
      label: "",
      width: 9,
      align: "end",
      render: (task) => <MenuButton name={task.name} items={items(task)} onPick={(id) => pick(task, id)} />,
    },
  ];
  const list = (title: string, rows: Task[]) =>
    rows.length > 0 && (
      <Panel title={title}>
        <DataTable caption={title} columns={columns} rows={rows} rowKey={(task) => task.id} minWidth={620} />
      </Panel>
    );
  const queue = [...running, ...waiting];
  const total = queue.reduce((sum, task) => sum + task.duration, 0);
  const done = queue.reduce((sum, task) => sum + (task.duration * share(task)) / 100, 0);
  return (
    <>
      <PageHeader
        title={text.nav.tasks}
        description={fill(t.description, {
          running: running.length,
          waiting: waiting.length,
          failed: failed.length,
        })}
        actions={
          <>
            {finished.length > 0 && <Button onClick={() => run(() => library.hideFinished())}>{t.clear}</Button>}
            {start}
          </>
        }
      />
      {queue.length > 0 && (
        <Panel>
          <Progress label={t.total} size="lg" value={total ? (done / total) * 100 : 0} />
        </Panel>
      )}
      <div className="with-side">
        <div className="stack">
          {list(t.now, running)}
          {list(t.waiting, waiting)}
          {failed.length > 0 && (
            <Panel title={t.failed}>
              {failed.map((task) => (
                <Notice
                  key={task.id}
                  tone="negative"
                  title={[task.name, kindOf(task)].filter(Boolean).join(", ")}
                  actions={<Button onClick={() => pick(task, "retry")}>{text.task.retry}</Button>}
                >
                  {sentenceOf({ code: task.problem ?? "unexpected" }, text.failures)}
                </Notice>
              ))}
            </Panel>
          )}
          {list(t.finished, finished)}
        </div>
        <Resources />
      </div>
      <Ready />
    </>
  );
}
