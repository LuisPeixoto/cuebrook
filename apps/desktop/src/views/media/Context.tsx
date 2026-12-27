import {
  Button,
  type ChipProps,
  DataTable,
  EmptyState,
  fill,
  formatTime,
  KeyValues,
  MarkedRow,
  type MarkTone,
  Notice,
  PageHeader,
  Panel,
  Progress,
  Segmented,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { Category, ContextView, Speech } from "../../lib/library.ts";
import { hrefOf } from "../../lib/router.ts";
import { useSound } from "../../lib/sound.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { MindSelect, useMinds, useSending } from "../Mind.tsx";

const tones: Record<Speech, ChipProps["tone"]> = {
  narration: "positive",
  direct: "accent",
  quote: "violet",
  question: "info",
  answer: "accent",
  comment: "positive",
};
/** People in blue, parties in violet, the rest of the names in amber, and terms in green. */
const colors: Record<Category, MarkTone> = {
  official: 1,
  name: 1,
  military: 1,
  party: 4,
  organisation: 5,
  institution: 5,
  acronym: 5,
  place: 6,
  diplomacy: 3,
  economy: 3,
  other: 3,
};
const SHOWN = 300;

/** Who and what is named in a recording, and how each passage is said. It never says if something is true. */
export function Context({ media }: { media: string }) {
  const text = useText();
  const { value, problem } = useRead((library) => library.readContext(media), `context ${media}`, "text", "library");
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library");
  if (value === undefined || !file.value) return <Reading problem={problem ?? file.problem} />;
  if (!value)
    return (
      <div className="alone">
        <h1 className="cb-hidden">{text.context.title}</h1>
        <EmptyState title={text.review.noText} />
        <Ready />
      </div>
    );
  return <Desk media={media} name={file.value.name} length={file.value.probe.duration ?? 0} view={value} />;
}

function Desk({ media, name, length, view }: { media: string; name: string; length: number; view: ContextView }) {
  const text = useText();
  const t = text.context;
  const words = useWords();
  const { library, run, live } = useDesk();
  const sound = useSound(media);
  const minds = useMinds();
  const sending = useSending();
  const [show, setShow] = useState("all");
  const [chosen, setChosen] = useState<string | null>(null);
  const tasks = useRead((library) => library.readTasks(), "tasks", "tasks").value;
  const task = tasks?.find(
    (one) => one.kind === "study" && one.layer === view.layer && ["waiting", "running"].includes(one.state),
  );
  const going = task && live.tasks[task.id];
  const lines = view.lines.filter(
    (one) =>
      show === "all" ||
      (show === "direct" && (one.speech === "direct" || one.speech === "quote")) ||
      (show === "pairs" && (one.speech === "question" || one.speech === "answer")),
  );
  const letters = view.lines.reduce((sum, one) => sum + one.bits.reduce((all, bit) => all + bit.text.length, 0), 0);
  const find = () =>
    minds.mind &&
    sending.ask([minds.service], letters * 3, () => {
      void run(() => library.studyText(view.layer, { parts: ["context"], mind: minds.mind!, language: view.language }));
    });
  return (
    <>
      <PageHeader
        title={t.title}
        description={`${name}, ${words.duration(length)}`}
        actions={
          <>
            <Button href={hrefOf({ page: "media", media, step: "analysis" })}>{t.back}</Button>
            <Button
              variant="primary"
              icon="plus"
              disabled={!chosen}
              title={chosen ? undefined : t.chosen}
              href={chosen ? hrefOf({ page: "glossaries" }, { term: chosen }) : undefined}
            >
              {t.add}
            </Button>
          </>
        }
      />
      <div className="with-side">
        <Panel
          title={t.marked}
          actions={
            <Segmented
              label={t.show}
              value={show}
              onChange={setShow}
              options={(["all", "direct", "pairs"] as const).map((value) => ({ value, label: t.shows[value] }))}
            />
          }
        >
          {!lines.length && <EmptyState title={t.empty} />}
          <div>
            {lines.slice(0, SHOWN).map((one) => (
              <MarkedRow
                key={one.segment}
                label={one.speech ? t.speech[one.speech] : undefined}
                tone={one.speech ? tones[one.speech] : undefined}
                language={view.language}
                time={
                  <a
                    className="text-small"
                    href={hrefOf({ page: "media", media, step: "transcript" }, { at: String(one.from) })}
                  >
                    {formatTime(one.from)}
                  </a>
                }
                parts={one.bits.map((bit) => ({
                  text: bit.text,
                  tone: bit.category ? colors[bit.category] : undefined,
                  title: bit.category ? text.categories[bit.category] : undefined,
                }))}
              />
            ))}
          </div>
          {lines.length > SHOWN && <p className="quiet text-small">{fill(t.more, { count: SHOWN })}</p>}
          <p className="quiet text-small">{t.fair}</p>
        </Panel>
        <div className="stack">
          <Panel title={t.found}>
            <DataTable
              caption={t.found}
              rows={view.names.slice(0, SHOWN)}
              rowKey={(one) => one.name}
              selected={chosen ?? undefined}
              onSelect={(name) => setChosen(name === chosen ? null : name)}
              minWidth={280}
              dense
              empty={t.noNames}
              columns={[
                {
                  id: "name",
                  label: t.name,
                  width: 46,
                  render: (one) => (
                    <span className="stacked">
                      <span>{one.name}</span>
                      {one.office && <small className="quiet">{words.inLanguage(one.office.title)}</small>}
                    </span>
                  ),
                },
                { id: "kind", label: t.kind, width: 34, render: (one) => text.categories[one.category] },
                { id: "times", label: t.times, width: 20, align: "end", render: (one) => words.number(one.times) },
              ]}
            />
            {view.old && <Notice tone="warning" title={text.analysis.old} />}
            {task ? (
              <Progress
                label={text.analysis.working}
                hint={text.analysis.workingHint}
                value={going ? (going.done / going.total) * 100 : 0}
              />
            ) : (
              <>
                <p className="quiet text-small">{t.findHint}</p>
                <MindSelect minds={minds} />
                <Button icon="spark" full disabled={!minds.mind} onClick={find}>
                  {view.engine ? text.analysis.again : t.find}
                </Button>
              </>
            )}
          </Panel>
          <Panel title={t.doubts}>
            {!view.doubts.length && <p className="quiet">{t.noDoubts}</p>}
            {view.doubts.slice(0, 20).map((one) => (
              <div key={`${one.heard} ${one.name}`} className="stack-tight">
                <KeyValues
                  items={[
                    { label: t.heard, value: <strong>“{one.heard}”</strong> },
                    { label: t.suggestion, value: <strong>{one.name}</strong> },
                    { label: t.times, value: words.count(one.segments.length, t.timesHeard) },
                  ]}
                />
                <div className="cb-row">
                  <Button icon="play" variant="quiet" onClick={() => sound.play(one.from, one.to)}>
                    {t.listen}
                  </Button>
                  <Button onClick={() => run(() => library.keepName(view.layer, one.heard))}>{t.keep}</Button>
                  <Button variant="strong" onClick={() => run(() => library.useName(view.layer, one.heard, one.name))}>
                    {t.use}
                  </Button>
                </div>
              </div>
            ))}
            {view.doubts.length > 0 && <p className="quiet text-small">{t.kept}</p>}
          </Panel>
        </div>
      </div>
      {sending.dialog}
      <Ready />
    </>
  );
}
