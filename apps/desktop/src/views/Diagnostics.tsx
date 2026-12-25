import { Button, Chip, DataTable, Dialog, fill, Icon, Notice, Panel, Segmented, Select } from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { LogLine } from "../lib/library.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

const tones = { info: "info", warning: "warning", error: "negative" } as const;

export function Diagnostics() {
  const text = useText();
  const t = text.diagnostics;
  const words = useWords();
  const { library, run } = useDesk();
  const [level, setLevel] = useState<keyof typeof t.levels>("all");
  const [module, setModule] = useState("");
  const [faults, setFaults] = useState<number | null>(null);
  const { value, problem } = useRead(async (library) => {
    const start = performance.now();
    const state = await library.state();
    const time = Math.max(1, Math.round(performance.now() - start));
    // With a library that does not open, the log is what is left to say why.
    const health = state.problem ? null : await library.readHealth();
    return { state, time, health, log: await library.readLog() };
  }, "diagnostics");
  if (!value) return <Reading problem={problem} />;
  const { state, time, health, log } = value;
  const lines = log.filter((line) => (level === "all" || line.level === level) && (!module || line.module === module));
  const sentence = (line: LogLine) => {
    const known = (t.notes as Record<string, string>)[line.note];
    return known ? fill(known, line) : line.note;
  };
  return (
    <>
      <div className="health">
        <State
          good={!!health}
          title={t.database}
          detail={health ? fill(t.databaseOk, { version: health.libraryVersion }) : t.databaseBad}
        />
        <State good={!!health?.hasTools} title={t.tools} detail={state.hasTools ? t.toolsOk : t.toolsBad} />
        <State good title={t.link} detail={fill(t.linkOk, { time })} />
      </div>
      <Panel title={t.log}>
        <div className="tools">
          <Segmented
            label={t.level}
            value={level}
            onChange={(value) => setLevel(value as typeof level)}
            options={Object.entries(t.levels).map(([value, label]) => ({ value, label }))}
          />
          <Select
            label={t.module}
            hideLabel
            value={module}
            onChange={(event) => setModule(event.target.value)}
            options={[
              { value: "", label: t.allModules },
              ...Object.entries(t.modules).map(([value, label]) => ({ value, label })),
            ]}
          />
        </div>
        <div className="log">
          <DataTable
            caption={t.log}
            dense
            rows={lines.map((line, index) => ({ ...line, key: `${line.at} ${index}` }))}
            rowKey={(line) => line.key}
            minWidth={840}
            columns={[
              { id: "at", label: t.time, width: 24, render: (line) => words.exact(line.at) },
              {
                id: "level",
                label: t.level,
                width: 15,
                render: (line) => <Chip tone={tones[line.level]}>{t.levelNames[line.level]}</Chip>,
              },
              { id: "module", label: t.module, width: 14, render: (line) => t.modules[line.module] },
              { id: "message", label: t.message, width: 47, render: sentence },
            ]}
          />
        </div>
      </Panel>
      <div className="settings-pair">
        <Panel title={t.repair}>
          <div>
            <Button
              disabled={!health}
              onClick={async () => setFaults((await run(() => library.checkLibrary())) ?? null)}
            >
              {t.checkDatabase}
            </Button>
          </div>
          {faults !== null && (
            <Notice
              tone={faults ? "negative" : "positive"}
              title={faults ? words.count(faults, text.counts.faults) : t.checkOk}
            />
          )}
          <p className="quiet text-small">{t.repairHint}</p>
        </Panel>
        <Panel title={t.support}>
          <p>{t.supportBody}</p>
        </Panel>
      </div>
      <Ready />
    </>
  );
}

function State({ good, title, detail }: { good: boolean; title: string; detail: string }) {
  return (
    <div className="state" data-good={good}>
      <strong>
        <Icon name={good ? "check" : "warn"} size={18} />
        {title}
      </strong>
      <span>{detail}</span>
    </div>
  );
}

/** Shows the whole report before anything is saved. */
export function ReportButton() {
  const text = useText();
  const t = text.diagnostics;
  const { library, run } = useDesk();
  const [report, setReport] = useState<string | null>(null);
  return (
    <>
      <Button variant="primary" onClick={async () => setReport((await run(() => library.readReport())) ?? null)}>
        {t.report}
      </Button>
      {report !== null && (
        <Dialog
          open
          onClose={() => setReport(null)}
          title={t.reportTitle}
          actions={
            <>
              <Button onClick={() => setReport(null)}>{text.common.close}</Button>
              <Button
                variant="primary"
                onClick={async () => {
                  if (await run(() => library.saveReport(t.saveReport))) setReport(null);
                }}
              >
                {t.saveReport}
              </Button>
            </>
          }
        >
          <p>{t.supportBody}</p>
          <pre className="report" tabIndex={0} aria-label={t.reportTitle}>
            {report}
          </pre>
        </Dialog>
      )}
    </>
  );
}
