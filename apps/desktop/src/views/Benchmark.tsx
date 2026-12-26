import { Button, DataTable, EmptyState, fill, Notice, PageHeader, Panel, Progress } from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Measure } from "../lib/library.ts";
import { hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

export function Benchmark() {
  const text = useText();
  const t = text.benchmark;
  const words = useWords();
  const { library, run } = useDesk();
  const { value: models, problem } = useRead((library) => library.readModels(), "models", "models");
  const { value: acceleration, again } = useRead((library) => library.readAcceleration(), "acceleration", "tasks");
  const tasks = useRead((library) => library.readTasks(), "tasks", "tasks").value;
  const [measuring, setMeasuring] = useState<string | null>(null);
  if (!models || !acceleration || !tasks) return <Reading problem={problem} />;

  const installed = models.models.filter((model) => model.kind === "speech" && model.state === "installed");
  const nameOf = (one: Measure) => models.models.find((model) => model.id === one.model)?.name ?? one.model;
  const speed = (one: Measure) => one.sound / Math.max(1, one.took);
  const measures = acceleration.measures
    .filter((one) => installed.some((model) => model.id === one.model))
    .sort((a, b) => speed(b) - speed(a));
  const fastest = measures.length ? speed(measures[0]) : 1;
  const busy = tasks.some((task) => task.state === "running");
  // One at a time, or each would measure the others too.
  const measure = async () => {
    for (const model of installed) {
      setMeasuring(model.name);
      const done = await run(() => library.measureModel(model.id));
      if (!done) break;
      again();
    }
    setMeasuring(null);
  };
  const start = (
    <Button variant="primary" icon="cpu" busy={!!measuring} disabled={busy} onClick={() => void measure()}>
      {measures.length ? t.again : t.run}
    </Button>
  );
  if (!installed.length || (!measures.length && !measuring && !busy)) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{t.title}</h1>
        <EmptyState
          title={installed.length ? t.empty : t.none}
          actions={installed.length ? start : <Button href={hrefOf({ page: "models" })}>{text.nav.models}</Button>}
        >
          {installed.length ? t.emptyBody : t.noneBody}
        </EmptyState>
        <Ready />
      </div>
    );
  }
  return (
    <>
      <PageHeader title={t.title} description={t.description} actions={start} />
      {busy && !measuring && <Notice tone="info" title={t.busy} />}
      <p role="status" className="quiet">
        {measuring && fill(t.running, { name: measuring })}
      </p>
      {measures.length > 0 && (
        <>
          <div className="settings-pair">
            <Panel title={t.speed}>
              <p className="quiet text-small">{t.speedHint}</p>
              {measures.map((one) => (
                <Progress
                  key={one.model}
                  label={nameOf(one)}
                  tone="info"
                  value={(speed(one) / fastest) * 100}
                  detail={fill(t.times, { count: words.number(speed(one), 1) })}
                />
              ))}
            </Panel>
            <Panel title={t.errors}>
              <p className="quiet text-small">{t.errorsHint}</p>
              {measures.map((one) => (
                <Progress
                  key={one.model}
                  label={nameOf(one)}
                  tone="accent"
                  value={Math.min(100, one.errors * 100)}
                  detail={`${words.number(one.errors * 100, 1)}%`}
                />
              ))}
            </Panel>
          </div>
          <Panel title={t.details}>
            <DataTable
              caption={t.details}
              minWidth={620}
              rows={measures}
              rowKey={(one) => one.model}
              columns={[
                {
                  id: "model",
                  label: text.models.model,
                  width: 36,
                  render: (one) => <a href={hrefOf({ page: "model", model: one.model })}>{nameOf(one)}</a>,
                },
                {
                  id: "hour",
                  label: t.hour,
                  width: 20,
                  align: "end",
                  render: (one) => words.duration(3_600_000 / speed(one)),
                },
                { id: "where", label: t.where, width: 22, render: (one) => (one.card ? t.card : text.model.processor) },
                { id: "when", label: t.when, width: 22, render: (one) => words.when(one.at) },
              ]}
            />
          </Panel>
        </>
      )}
      <Ready />
    </>
  );
}
