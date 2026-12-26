import { Button, Chip, DataTable, Dialog, EmptyState, fill, PageHeader, Panel, Select } from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { csv } from "../lib/csv.ts";
import { useText } from "../lib/i18n/index.tsx";
import type { Task } from "../lib/library.ts";
import { hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";
import { taskHref, taskTones, useModelNames, useTaskKind } from "./Tasks.tsx";

const DAY = 86_400_000;
const periods = ["7", "30", "all"] as const;

export function History() {
  const text = useText();
  const t = text.history;
  const words = useWords();
  const { library, run } = useDesk();
  const nameOf = useModelNames();
  const kindOf = useTaskKind();
  const { value, problem } = useRead((library) => library.readTasks(), "tasks", "tasks", "library");
  const [period, setPeriod] = useState<(typeof periods)[number]>("30");
  const [engine, setEngine] = useState("");
  const [asked, setAsked] = useState(false);
  const [opened] = useState(() => Date.now());
  if (!value) return <Reading problem={problem} />;

  const whenOf = (task: Task) => task.finished ?? task.created;
  const runs = value
    .filter((task) => !task.forgotten && ["done", "failed", "cancelled"].includes(task.state))
    .sort((a, b) => whenOf(b) - whenOf(a));
  if (!runs.length) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{text.nav.history}</h1>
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
        <Ready />
      </div>
    );
  }
  const engines = [...new Set(runs.map(nameOf))].sort();
  const since = period === "all" ? 0 : opened - Number(period) * DAY;
  const shown = runs.filter((task) => whenOf(task) >= since && (!engine || nameOf(task) === engine));
  const took = (task: Task) => (task.started && task.finished ? task.finished - task.started : null);
  const save = () =>
    run(() =>
      library.saveTable(
        t.fileName,
        csv([
          [t.when, t.file, t.project, t.engine, `${t.time} (s)`, t.result],
          ...shown.map((task) => [
            new Date(whenOf(task)).toISOString(),
            task.name,
            task.projectName,
            nameOf(task),
            Math.round((took(task) ?? 0) / 1000),
            text.task.states[task.state],
          ]),
        ]),
      ),
    );
  return (
    <>
      <PageHeader
        title={text.nav.history}
        description={fill(t.description, { count: runs.length, date: words.date(whenOf(runs[runs.length - 1])) })}
        actions={
          <>
            <Button icon="down" onClick={() => void save()} disabled={!shown.length}>
              {t.export}
            </Button>
            <Button variant="danger" icon="trash" onClick={() => setAsked(true)}>
              {t.clear}
            </Button>
          </>
        }
      />
      <div className="settings-pair">
        <Select
          label={t.period}
          value={period}
          options={periods.map((id) => ({ value: id, label: t.periods[id] }))}
          onChange={(event) => setPeriod(event.target.value as typeof period)}
        />
        <Select
          label={t.engine}
          value={engine}
          options={[{ value: "", label: t.engines }, ...engines.map((name) => ({ value: name, label: name }))]}
          onChange={(event) => setEngine(event.target.value)}
        />
      </div>
      <Panel>
        <DataTable
          caption={text.nav.history}
          minWidth={760}
          rows={shown}
          rowKey={(task) => task.id}
          empty={t.none}
          columns={[
            { id: "when", label: t.when, width: 18, render: (task) => words.when(whenOf(task)) },
            {
              id: "file",
              label: t.file,
              width: 30,
              render: (task) => (
                <span className="stacked">
                  <a href={taskHref(task)}>{task.name}</a>
                  {kindOf(task) && <small className="quiet">{kindOf(task)}</small>}
                </span>
              ),
            },
            { id: "engine", label: t.engine, width: 24, render: nameOf },
            {
              id: "time",
              label: t.time,
              width: 13,
              align: "end",
              render: (task) => (took(task) === null ? "" : words.duration(took(task)!)),
            },
            {
              id: "result",
              label: t.result,
              width: 15,
              render: (task) => <Chip tone={taskTones[task.state]}>{text.task.states[task.state]}</Chip>,
            },
          ]}
        />
        <p className="quiet text-small">{t.keeps}</p>
      </Panel>
      {asked && (
        <Dialog
          open
          onClose={() => setAsked(false)}
          title={t.clearTitle}
          actions={
            <>
              <Button onClick={() => setAsked(false)}>{text.common.cancel}</Button>
              <Button
                variant="danger"
                onClick={async () => {
                  await run(() => library.forgetFinished());
                  setAsked(false);
                }}
              >
                {t.clear}
              </Button>
            </>
          }
        >
          <p>{fill(t.clearBody, { count: runs.length })}</p>
        </Dialog>
      )}
      <Ready />
    </>
  );
}
