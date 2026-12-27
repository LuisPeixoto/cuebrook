import {
  Button,
  Chip,
  DataTable,
  Dialog,
  EmptyState,
  fill,
  formatTime,
  Notice,
  PageHeader,
  Panel,
  Progress,
  QuoteRow,
  Segmented,
  Select,
  TextArea,
} from "@cuebrook/ui";
import { useState, type ReactNode } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useLanguage, useText } from "../../lib/i18n/index.tsx";
import type { AnalysisView, Linked, Media, Speaker, StudyPart } from "../../lib/library.ts";
import { go, hrefOf } from "../../lib/router.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { languageCodes, useWords } from "../../lib/words.ts";
import { MindSelect, useMinds, useSending } from "../Mind.tsx";
import { useEngineName } from "../Tasks.tsx";

const tabs = ["summary", "chapters", "quotes", "minutes", "notes"] as const;
type Tab = (typeof tabs)[number];
const sizes = ["short", "medium", "long"] as const;

/** What a recording is about. Each sentence leads to the moment of the sound it comes from. */
export function Analysis({ media, query }: { media: string; query: URLSearchParams }) {
  const text = useText();
  const view = useRead((library) => library.readAnalysis(media), `analysis ${media}`, "text", "library");
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library");
  const people = useRead((library) => library.readSpeakers(media), `speakers ${media}`, "library").value;
  if (view.value === undefined || !file.value || !people) return <Reading problem={view.problem ?? file.problem} />;
  if (!view.value)
    return (
      <div className="alone">
        <h1 className="cb-hidden">{text.analysis.title}</h1>
        <EmptyState
          title={text.review.noText}
          actions={
            <Button variant="primary" href={hrefOf({ page: "transcribe" }, { media })}>
              {text.transcribe.title}
            </Button>
          }
        />
        <Ready />
      </div>
    );
  const tab = tabs.find((one) => one === query.get("tab")) ?? "summary";
  return <Desk file={file.value} view={view.value} people={people} tab={tab} />;
}

function Desk({ file, view, people, tab }: { file: Media; view: AnalysisView; people: Speaker[]; tab: Tab }) {
  const text = useText();
  const t = text.analysis;
  const words = useWords();
  const nameOf = useEngineName();
  const { library, run, live } = useDesk();
  const media = file.id;
  const [size, setSize] = useState<(typeof sizes)[number]>("medium");
  const [asking, setAsking] = useState<StudyPart[] | null>(null);
  const [noting, setNoting] = useState<string | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  const [used, setUsed] = useState(false);
  const tasks = useRead((library) => library.readTasks(), "tasks", "tasks").value;
  const task = tasks?.find(
    (one) => one.kind === "study" && one.layer === view.layer && ["waiting", "running"].includes(one.state),
  );
  const going = task && live.tasks[task.id];
  const { summary, minutes } = view;
  const providers = useRead((library) => library.readProviders(), "providers").value;
  /** The engine is the id of a service when the text left this computer. */
  const away = !!summary && !!providers?.some((one) => one.id === summary.engine);
  const lines = new Map(view.lines.map((one) => [one.segment, one]));
  const who = (id: string | null | undefined) => people.find((one) => one.id === id)?.name;
  const link = (from: number) => (
    <a href={hrefOf({ page: "media", media, step: "transcript" }, { at: String(from) })}>{formatTime(from)}</a>
  );
  const copy = async (key: string, said: string) => {
    await navigator.clipboard.writeText(said);
    setCopied(key);
    setTimeout(() => setCopied(null), 2000);
  };
  const listOf = (list: Linked[], none: string) =>
    list.length ? (
      <ul className="plain-list">
        {list.map((one) => (
          <li key={`${one.segment} ${one.text}`}>
            {one.text} {link(one.from)}
          </li>
        ))}
      </ul>
    ) : (
      <p className="quiet">{none}</p>
    );
  const made = summary && (
    <Chip tone={away ? "warning" : "positive"}>
      {away ? fill(t.outside, { name: nameOf(summary.engine) }) : t.here}
    </Chip>
  );
  const facts = summary
    ? size === "long"
      ? summary.facts
      : [...summary[size]].sort((a, b) => a - b).flatMap((at) => summary.facts[at] ?? [])
    : [];
  const notes = view.lines.filter((one) => one.note.trim());

  const summaryPanel = summary && (
    <Panel title={t.summary}>
      <p className="text-transcript summary" lang={summary.language}>
        {facts.map((one) => (
          <span key={`${one.segment} ${one.text}`}>
            {one.text} {link(one.from)}{" "}
          </span>
        ))}
      </p>
      <div className="line">
        <span className="cb-row">
          {made}
          <Chip>{t.instead}</Chip>
        </span>
        <Segmented
          label={t.size}
          value={size}
          onChange={(value) => setSize(value as typeof size)}
          options={sizes.map((value) => ({ value, label: t.sizes[value] }))}
        />
      </div>
    </Panel>
  );
  const titlesPanel = summary && summary.titles.length > 0 && (
    <Panel title={t.titles}>
      {summary.titles.map((title) => (
        <div key={title} className="line">
          <span lang={summary.language}>{title}</span>
          <Button
            variant="quiet"
            disabled={title === file.name}
            onClick={() => run(async () => (await library.renameMedia(media, title), setUsed(true)))}
          >
            {t.useTitle}
          </Button>
        </div>
      ))}
      <p role="status" className="quiet text-small">
        {used && t.used}
      </p>
    </Panel>
  );
  const chaptersPanel = summary && (
    <Panel
      title={t.chapters}
      actions={
        summary.chapters.length > 0 && (
          <Button
            icon="copy"
            variant="quiet"
            onClick={() =>
              void copy("chapters", summary.chapters.map((one) => `${formatTime(one.from)} ${one.title}`).join("\n"))
            }
          >
            {copied === "chapters" ? t.copied : t.copyChapters}
          </Button>
        )
      }
    >
      <DataTable
        caption={t.chapters}
        rows={summary.chapters}
        rowKey={(one) => one.segment}
        minWidth={560}
        columns={[
          { id: "from", label: t.begins, width: 16, render: (one) => link(one.from) },
          { id: "title", label: t.subject, width: 34, render: (one) => one.title },
          {
            id: "length",
            label: t.length,
            width: 16,
            align: "end",
            render: (one) => words.duration(Math.max(0, one.to - one.from)),
          },
          { id: "about", label: t.about, width: 34, render: (one) => one.about },
        ]}
      />
    </Panel>
  );
  const quotesPanel = (most: number) =>
    summary && (
      <Panel title={t.quotes}>
        {summary.quotes.slice(0, most).map((id) => {
          const one = lines.get(id);
          return (
            one && (
              <QuoteRow
                key={id}
                text={one.text}
                language={view.language}
                who={who(one.speaker)}
                time={link(one.from)}
                copyLabel={copied === id ? t.copied : t.copy}
                onCopy={() =>
                  void copy(
                    id,
                    `“${one.text}” (${[who(one.speaker), formatTime(one.from)].filter(Boolean).join(", ")})`,
                  )
                }
              />
            )
          );
        })}
        {summary.quotes.length > most && (
          <a href={hrefOf({ page: "media", media, step: "analysis" }, { tab: "quotes" })}>{t.seeAll}</a>
        )}
      </Panel>
    );
  const pairsPanel = (most: number) => (
    <Panel title={t.pairs}>
      {!view.pairs.length && <p className="quiet">{t.noPairs}</p>}
      {view.pairs.slice(0, most).map((pair) => {
        const [question, answer] = [lines.get(pair.question), lines.get(pair.answer)];
        return (
          question &&
          answer && (
            <div key={pair.question} className="stack-tight" lang={view.language} dir="auto">
              <strong>{question.text}</strong>
              <span>{answer.text}</span>
              <span>{link(question.from)}</span>
            </div>
          )
        );
      })}
      {view.pairs.length > 0 && <p className="quiet text-small">{words.count(view.pairs.length, t.pairCount)}</p>}
      {view.pairs.length > most && (
        <a href={hrefOf({ page: "media", media, step: "analysis" }, { tab: "quotes" })}>{t.seeAll}</a>
      )}
    </Panel>
  );
  const topicsPanel = summary && summary.topics.length > 0 && (
    <Panel title={t.topics}>
      <div className="chips">
        {summary.topics.map(([word, times]) => (
          <a key={word} href={hrefOf({ page: "media", media, step: "find" }, { q: word })}>
            <Chip>{`${word} ${words.number(times)}`}</Chip>
          </a>
        ))}
      </div>
    </Panel>
  );
  const minutesPanel = minutes ? (
    <Panel
      title={t.minutes}
      actions={
        <Button
          icon="copy"
          variant="quiet"
          onClick={() =>
            void copy(
              "minutes",
              [
                file.name,
                ...(people.length ? [`\n${t.people}: ${people.map((one) => one.name).join(", ")}`] : []),
                `\n${t.decisions}`,
                ...(minutes.decisions.length ? minutes.decisions.map((one) => `- ${one.text}`) : [t.noDecisions]),
                `\n${t.next}`,
                ...(minutes.next.length ? minutes.next.map((one) => `- ${one.text}`) : [t.noNext]),
              ].join("\n"),
            )
          }
        >
          {copied === "minutes" ? t.copied : t.copyMinutes}
        </Button>
      }
    >
      {minutes.old && <Notice tone="warning" title={t.old} />}
      {people.length > 0 && (
        <>
          <h3 className="text-strong">{t.people}</h3>
          <p>{people.map((one) => one.name).join(", ")}</p>
        </>
      )}
      <h3 className="text-strong">{t.decisions}</h3>
      {listOf(minutes.decisions, t.noDecisions)}
      <h3 className="text-strong">{t.next}</h3>
      {listOf(minutes.next, t.noNext)}
      <span className="cb-row">
        <Chip>{t.instead}</Chip>
      </span>
    </Panel>
  ) : null;
  const newNote = (
    <Button icon="plus" onClick={() => setNoting(notes[0]?.segment ?? view.lines[0].segment)}>
      {t.newNote}
    </Button>
  );

  const bodies: Record<Tab, ReactNode> = {
    summary: (
      <div className="with-side">
        <div className="stack">
          {summaryPanel}
          {titlesPanel}
          {chaptersPanel}
        </div>
        <div className="stack">
          {quotesPanel(3)}
          {pairsPanel(2)}
          {topicsPanel}
          <Panel title={t.minutesAndNotes}>
            <p className="quiet text-small">{t.minutesHint}</p>
            <span className="cb-row">
              {minutes ? (
                <Button href={hrefOf({ page: "media", media, step: "analysis" }, { tab: "minutes" })}>
                  {t.minutes}
                </Button>
              ) : (
                <Button disabled={!!task} onClick={() => setAsking(["minutes"])}>
                  {t.makeMinutes}
                </Button>
              )}
              {newNote}
            </span>
          </Panel>
        </div>
      </div>
    ),
    chapters: (
      <div className="stack">
        {chaptersPanel}
        {topicsPanel}
      </div>
    ),
    quotes: (
      <div className="with-side">
        {quotesPanel(200)}
        {pairsPanel(200)}
      </div>
    ),
    minutes: minutesPanel ?? (
      <EmptyState
        title={t.minutes}
        actions={
          <Button variant="primary" disabled={!!task} onClick={() => setAsking(["minutes"])}>
            {t.makeMinutes}
          </Button>
        }
      >
        {t.minutesHint}
      </EmptyState>
    ),
    notes: (
      <Panel title={t.notes} actions={newNote}>
        {!notes.length && <p className="quiet">{t.noNotes}</p>}
        {notes.map((one) => (
          <div key={one.segment} className="line">
            <span className="stacked">
              <span className="pre-line">{one.note}</span>
              <small className="quiet" lang={view.language} dir="auto">
                {one.text}
              </small>
            </span>
            <span className="cb-row">
              {link(one.from)}
              <Button variant="quiet" onClick={() => setNoting(one.segment)}>
                {text.translation.write}
              </Button>
            </span>
          </div>
        ))}
      </Panel>
    ),
  };
  // Notes, questions and answers need no model, so they are there from the start.
  const waiting = !summary && tab !== "notes" && tab !== "minutes";
  return (
    <>
      <PageHeader
        title={t.title}
        description={file.name}
        actions={
          <>
            <Button icon="users" href={hrefOf({ page: "media", media, step: "context" })}>
              {t.context}
            </Button>
            <Button icon="edit" href={hrefOf({ page: "media", media, step: "review" })}>
              {t.review}
            </Button>
            <Button icon="spark" disabled={!!task} onClick={() => setAsking(["summary"])}>
              {summary ? t.again : t.make}
            </Button>
          </>
        }
      />
      <span>
        <Segmented
          label={t.tabs}
          value={tab}
          onChange={(value) =>
            go({ page: "media", media, step: "analysis" }, value === "summary" ? {} : { tab: value })
          }
          options={tabs.map((value) => ({ value, label: t.tab[value] }))}
        />
      </span>
      {task && (
        <Panel>
          <Progress label={t.working} hint={t.workingHint} value={going ? (going.done / going.total) * 100 : 0} />
        </Panel>
      )}
      {summary?.old && !task && (
        <Notice
          tone="warning"
          title={t.old}
          actions={<Button onClick={() => setAsking(["summary"])}>{t.again}</Button>}
        />
      )}
      {waiting ? (
        <>
          <EmptyState
            title={t.empty}
            actions={
              <Button variant="primary" icon="spark" disabled={!!task} onClick={() => setAsking(["summary"])}>
                {t.make}
              </Button>
            }
          >
            {t.emptyBody}
          </EmptyState>
          {view.pairs.length > 0 && pairsPanel(20)}
        </>
      ) : (
        bodies[tab]
      )}
      {asking && <Ask view={view} parts={asking} onClose={() => setAsking(null)} />}
      {noting && <NoteDialog view={view} segment={noting} onClose={() => setNoting(null)} />}
      <Ready />
    </>
  );
}

/** Which engine reads the text, and in which language it writes. */
export function Ask({ view, parts, onClose }: { view: AnalysisView; parts: StudyPart[]; onClose: () => void }) {
  const text = useText();
  const t = text.analysis;
  const words = useWords();
  const own = useLanguage();
  const { library, run } = useDesk();
  const minds = useMinds();
  const sending = useSending();
  const said = view.summary?.language ?? view.minutes?.language;
  const [language, setLanguage] = useState(said ?? (languageCodes.includes(view.language) ? view.language : own));
  const letters = view.lines.reduce((sum, one) => sum + one.text.length, 0);
  const begin = () =>
    minds.mind &&
    // The same text goes once for each question about it.
    sending.ask([minds.service], letters * 4, () => {
      void run(() => library.studyText(view.layer, { parts, mind: minds.mind!, language }));
      onClose();
    });
  return (
    <>
      <Dialog
        open
        onClose={onClose}
        title={parts.includes("minutes") ? t.makeMinutes : t.ask}
        actions={
          <>
            <Button onClick={onClose}>{text.common.cancel}</Button>
            <Button variant="primary" disabled={!minds.mind} onClick={begin}>
              {t.startAsk}
            </Button>
          </>
        }
      >
        <MindSelect minds={minds} />
        <Select
          label={t.language}
          value={language}
          onChange={(event) => setLanguage(event.target.value)}
          options={languageCodes.map((code) => ({ value: code, label: words.language(code) }))}
        />
        {minds.options.length > 0 && <p className="quiet text-small">{text.mind.hint}</p>}
      </Dialog>
      {sending.dialog}
    </>
  );
}

/** A note is of a passage, so it goes with it wherever it goes. */
function NoteDialog({ view, segment, onClose }: { view: AnalysisView; segment: string; onClose: () => void }) {
  const text = useText();
  const t = text.analysis;
  const { library, run } = useDesk();
  const [at, setAt] = useState(segment);
  const [note, setNote] = useState(view.lines.find((one) => one.segment === segment)?.note ?? "");
  return (
    <Dialog
      open
      onClose={onClose}
      title={t.newNote}
      actions={
        <>
          <Button onClick={onClose}>{text.common.cancel}</Button>
          <Button
            variant="primary"
            onClick={async () => {
              await run(() => library.changeText(view.layer, { what: "note", id: at, note: note.trim() }));
              onClose();
            }}
          >
            {text.common.save}
          </Button>
        </>
      }
    >
      <Select
        label={t.noteAt}
        value={at}
        onChange={(event) => {
          setAt(event.target.value);
          setNote(view.lines.find((one) => one.segment === event.target.value)?.note ?? "");
        }}
        options={view.lines.map((one) => ({
          value: one.segment,
          label: `${formatTime(one.from)} ${one.text.slice(0, 60)}`,
        }))}
      />
      <TextArea
        label={t.note}
        rows={4}
        value={note}
        maxLength={2000}
        onChange={(event) => setNote(event.target.value)}
      />
    </Dialog>
  );
}
