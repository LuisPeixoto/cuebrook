import { Button, EmptyState, fill, Notice, PageHeader, Panel, Toggle } from "@cuebrook/ui";
import { useEffect, useRef } from "react";
import { Reading, Ready, sentenceOf } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Task } from "../lib/library.ts";
import { hrefOf } from "../lib/router.ts";
import type { Settings } from "../lib/settings.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";
import { taskHref } from "./Tasks.tsx";

type Choice = { settings: Settings; onChange: (part: Partial<Settings>) => void };

/** What ended and the user did not ask to end. */
const noticesOf = (tasks: Task[]) =>
  tasks
    .filter((task) => !task.forgotten && task.finished && (task.state === "done" || task.state === "failed"))
    .sort((a, b) => b.finished! - a.finished!);

function useSentence() {
  const text = useText();
  const t = text.notices;
  const words = useWords();
  return (task: Task) =>
    task.state === "done"
      ? {
          title: task.kind === "translate" ? t.translated : t.done,
          body: fill(t.doneBody, { name: task.name, duration: words.duration(task.duration) }),
        }
      : {
          title: task.kind === "translate" ? t.untranslated : t.failed,
          body: fill(t.failedBody, {
            name: task.name,
            problem: sentenceOf({ code: task.problem ?? "unexpected" }, text.failures),
          }),
        };
}

/** Tells the system about what ends while the window is not in front. Returns how many were not read. */
export function useNotices(tasks: Task[] | undefined, settings: Settings): number {
  const { library } = useDesk();
  const sentence = useSentence();
  const before = useRef<Map<string, Task["state"]>>(undefined);
  useEffect(() => {
    if (!tasks) return;
    // The first reading is what was already there, and not news.
    const known = before.current;
    before.current = new Map(tasks.map((task) => [task.id, task.state]));
    if (!known || document.hasFocus()) return;
    for (const task of noticesOf(tasks)) {
      const wanted = task.state === "done" ? settings.notifyDone : settings.notifyFailed;
      if (known.get(task.id) === task.state || wanted === "no") continue;
      const { title, body } = sentence(task);
      library.notify(title, body).catch(() => {});
    }
  });
  const proofs = useRead((library) => library.readAcceleration(), "acceleration", "tasks").value?.proofs ?? [];
  const seen = settings.seen ?? 0;
  return (
    noticesOf(tasks ?? []).filter((task) => task.finished! > seen).length +
    proofs.filter((proof) => (proof.fell ?? 0) > seen).length
  );
}

export function Notices({ settings, onChange }: Choice) {
  const text = useText();
  const t = text.notices;
  const words = useWords();
  const sentence = useSentence();
  const { library, run } = useDesk();
  const { value, problem } = useRead((library) => library.readTasks(), "tasks", "tasks", "library");
  const proofs = useRead((library) => library.readAcceleration(), "acceleration", "tasks").value?.proofs ?? [];
  const models = useRead((library) => library.readModels(), "models").value?.models;
  const providers = useRead((library) => library.readProviders(), "providers", "tasks").value;
  if (!value) return <Reading problem={problem} />;
  const all = noticesOf(value);
  const near = (providers ?? []).filter((one) => one.hasKey && one.limit > 0 && one.spent >= one.limit * 0.9);
  const fell = proofs.filter((proof) => proof.fell);
  const seen = settings.seen ?? 0;
  const fresh = all.filter((task) => task.finished! > seen).length + fell.filter((proof) => proof.fell! > seen).length;
  const today = new Date().setHours(0, 0, 0, 0);
  const groups = [
    { title: t.today, tasks: all.filter((task) => task.finished! >= today) },
    // The history has the rest.
    { title: t.before, tasks: all.filter((task) => task.finished! < today).slice(0, 30) },
  ];
  return (
    <>
      <PageHeader
        title={t.title}
        description={fresh ? fill(t.news, { count: fresh }) : t.noNews}
        actions={fresh > 0 && <Button onClick={() => onChange({ seen: Date.now() })}>{t.read}</Button>}
      />
      <div className="with-side">
        <div className="stack">
          {!all.length && !fell.length && !near.length && (
            <EmptyState
              title={t.empty}
              actions={
                <Button variant="primary" icon="plus" href={hrefOf({ page: "transcribe" })}>
                  {text.transcribe.title}
                </Button>
              }
            >
              {t.emptyBody}
            </EmptyState>
          )}
          {near.map((one) => (
            <Notice
              key={one.id}
              tone="warning"
              title={fill(one.spent >= one.limit ? t.limitReached : t.limitNear, {
                name: one.name || text.providers.compatible,
              })}
              actions={<Button href={hrefOf({ page: "providers" })}>{t.changeLimit}</Button>}
            >
              {fill(t.limitBody, { spent: words.money(one.spent), limit: words.money(one.limit) })}
            </Notice>
          ))}
          {fell.map((proof) => (
            <Notice
              key={proof.model}
              tone="warning"
              title={t.fell}
              actions={
                <Button href={hrefOf({ page: "settings", section: "performance" })}>{text.sections.performance}</Button>
              }
            >
              {fill(t.fellBody, {
                device: proof.device,
                model: models?.find((model) => model.id === proof.model)?.name ?? proof.model,
              })}{" "}
              {words.when(proof.fell!)}
            </Notice>
          ))}
          {groups.map(
            ({ title, tasks }) =>
              tasks.length > 0 && (
                <Panel key={title} title={title}>
                  {tasks.map((task) => {
                    const { title, body } = sentence(task);
                    const page = taskHref(task);
                    return (
                      <Notice
                        key={task.id}
                        tone={task.state === "done" ? "positive" : "negative"}
                        title={title}
                        actions={
                          task.state === "done" ? (
                            <Button href={page}>{t.open}</Button>
                          ) : (
                            <>
                              <Button onClick={() => run(() => library.retryTask(task.id))}>{text.task.retry}</Button>
                              <Button href={page}>{t.details}</Button>
                            </>
                          )
                        }
                      >
                        {body} {task.state === "failed" && task.saved > 0 && t.saved} {words.when(task.finished!)}
                      </Notice>
                    );
                  })}
                </Panel>
              ),
          )}
        </div>
        <NoticeChoice settings={settings} onChange={onChange} />
      </div>
      <Ready />
    </>
  );
}

export function NoticeChoice({ settings, onChange }: Choice) {
  const t = useText().notices;
  return (
    <Panel title={t.system}>
      <Toggle
        label={t.onDone}
        checked={settings.notifyDone === "yes"}
        onChange={(on) => onChange({ notifyDone: on ? "yes" : "no" })}
      />
      <Toggle
        label={t.onFailed}
        checked={settings.notifyFailed === "yes"}
        onChange={(on) => onChange({ notifyFailed: on ? "yes" : "no" })}
      />
      <p className="quiet text-small">{t.systemHint}</p>
    </Panel>
  );
}
