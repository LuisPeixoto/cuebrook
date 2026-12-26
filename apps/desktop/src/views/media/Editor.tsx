import {
  Button,
  Chip,
  EmptyState,
  fill,
  Panel,
  RowList,
  SegmentRow,
  Select,
  TextArea,
  type ReviewState,
} from "@cuebrook/ui";
import { useEffect, useMemo, useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { Change, LayerView, TextLine, TextView } from "../../lib/library.ts";
import { go, hrefOf } from "../../lib/router.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { useEngineName } from "../Tasks.tsx";
import { Rows } from "./Rows.tsx";
import { Writing } from "./Writing.tsx";

const keyOf = (line: TextLine) => (line.source ?? line.segment)!.id + (line.source ? "" : " alone");
export function stateOf(line: TextLine): ReviewState {
  if (!line.segment) return "pending";
  if (line.outdated) return "outdated";
  return line.segment.locked ? "approved" : line.segment.reviewed ? "reviewed" : "pending";
}

/** The translation of a file, beside what was said. */
export function TranslationEditor({ media, query }: { media: string; query: URLSearchParams }) {
  const text = useText();
  const t = text.translation;
  const words = useWords();
  const nameOf = useEngineName();
  const { value: layers, problem } = useRead((library) => library.readLayers(media), media, "library", "tasks", "text");
  if (!layers) return <Reading problem={problem} />;
  const translations = layers.filter((one) => one.kind === "translation");
  if (!translations.length) {
    const ready = layers.some((one) => one.kind === "transcript" && (one.segments > 0 || one.state === "done"));
    return (
      <div className="alone">
        <h1 className="cb-hidden">{text.steps.translation}</h1>
        <EmptyState
          title={ready ? t.empty : t.noText}
          actions={
            ready ? (
              <Button variant="primary" icon="plus" href={hrefOf({ page: "translate", media })}>
                {t.new}
              </Button>
            ) : (
              <Button variant="primary" href={hrefOf({ page: "transcribe" }, { media })}>
                {text.transcribe.title}
              </Button>
            )
          }
        >
          {ready ? t.emptyBody : t.noTextBody}
        </EmptyState>
        <Ready />
      </div>
    );
  }
  const layer =
    translations.find((one) => one.id === query.get("layer")) ??
    translations.find((one) => one.chosen && one.segments > 0) ??
    translations[0];
  const versions = translations.filter((one) => one.language === layer.language);
  const show = (id: string) => go({ page: "media", media, step: "translation" }, { layer: id });
  const versionName = (one: LayerView, at: number) =>
    fill(t.version, { number: at + 1, name: one.name || nameOf(one.engine) });
  return (
    <TextEditor
      key={layer.id}
      layer={layer}
      tools={
        <>
          <Select
            label={t.language}
            value={layer.language}
            onChange={(event) => {
              const same = translations.filter((one) => one.language === event.target.value);
              show((same.find((one) => one.chosen) ?? same[0]).id);
            }}
            options={[...new Set(translations.map((one) => one.language))].map((code) => ({
              value: code,
              label: words.language(code),
            }))}
          />
          <Select
            label={t.versionLabel}
            value={layer.id}
            onChange={(event) => show(event.target.value)}
            options={versions.map((one, at) => ({ value: one.id, label: versionName(one, at) }))}
          />
          {versions.length > 1 && (
            <Button href={hrefOf({ page: "media", media, step: "compare" }, { language: layer.language })}>
              {t.compare}
            </Button>
          )}
          <Button icon="globe" href={hrefOf({ page: "media", media, step: "languages" })}>
            {t.all}
          </Button>
          <Button icon="plus" href={hrefOf({ page: "translate", media })}>
            {t.new}
          </Button>
        </>
      }
    />
  );
}

/** What was said in a file, for who corrects it. */
export function TranscriptEditor({ media }: { media: string }) {
  const text = useText();
  const t = text.translation;
  const { value: layers, problem } = useRead((library) => library.readLayers(media), media, "library", "tasks", "text");
  const main = useRead((library) => library.mainLayer(media), `main ${media}`, "library", "tasks").value;
  if (!layers || main === undefined) return <Reading problem={problem} />;
  const layer = layers.find((one) => one.id === main);
  if (!layer) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{text.steps.transcript}</h1>
        <EmptyState
          title={t.noText}
          actions={
            <Button variant="primary" href={hrefOf({ page: "transcribe" }, { media })}>
              {text.transcribe.title}
            </Button>
          }
        >
          {t.noTextBody}
        </EmptyState>
        <Ready />
      </div>
    );
  }
  return (
    <TextEditor
      key={layer.id}
      layer={layer}
      tools={
        <Button icon="globe" href={hrefOf({ page: "translate", media })}>
          {t.new}
        </Button>
      }
    />
  );
}

export function TextEditor({ layer, tools }: { layer: LayerView; tools: React.ReactNode }) {
  const text = useText();
  const t = text.translation;
  const { library, run } = useDesk();
  const { value: view, problem } = useRead(
    (library) => library.readLayer(layer.id),
    layer.id,
    "text",
    "passage",
    "library",
  );
  const [chosen, setChosen] = useState<string | null>(null);
  const [writing, setWriting] = useState<string | null>(null);
  const lines = useMemo(() => view?.lines ?? [], [view]);
  const at = Math.max(
    0,
    lines.findIndex((line) => keyOf(line) === chosen),
  );
  const line = lines[at] as TextLine | undefined;
  const change = (what: Change) => run(() => library.changeText(layer.id, what));
  const undo = (redo: boolean) => run(() => library.undoText(layer.id, redo));
  const move = (step: number) => {
    const next = lines[Math.min(lines.length - 1, Math.max(0, at + step))];
    if (next) setChosen(keyOf(next));
  };

  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const command = event.ctrlKey || event.metaKey;
      const inField = (event.target as HTMLElement).closest("input, textarea, select, dialog");
      if (command && event.key.toLowerCase() === "z" && !inField) {
        event.preventDefault();
        void undo(event.shiftKey);
      }
      if (inField || command || event.altKey) return;
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        move(event.key === "ArrowDown" ? 1 : -1);
      }
      const onButton = (event.target as HTMLElement).closest("button, a");
      if (event.key === "Enter" && line && !onButton) {
        event.preventDefault();
        setChosen(keyOf(line));
        setWriting(keyOf(line));
      }
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  });
  if (!view) return <Reading problem={problem} />;

  const reviewed = lines.filter((one) => one.segment?.reviewed && !one.outdated).length;
  const outdated = lines.filter((one) => one.outdated).length;
  const isTranslation = view.source !== null;
  const save = (one: TextLine, said: string) => {
    if (one.segment) return void change({ what: "write", id: one.segment.id, text: said });
    const source = one.source!;
    void change({ what: "insert", from: source.from, to: source.to, text: said, source: source.id });
  };
  return (
    <>
      <h1 className="cb-hidden">{`${view.mediaName}, ${isTranslation ? text.steps.translation : text.steps.transcript}`}</h1>
      <div className="text-tools">
        {tools}
        <span className="end cb-row">
          <Button icon="undo" disabled={!view.undo} onClick={() => undo(false)}>
            {t.undo}
          </Button>
          <Button icon="redo" disabled={!view.redo} onClick={() => undo(true)}>
            {t.redo}
          </Button>
        </span>
      </div>
      <p role="status" className="quiet text-small">
        {fill(t.progress, { reviewed, total: lines.length })}
        {outdated > 0 && ` ${fill(t.outdatedCount, { count: outdated })}`}
        {layer.state === "running" && ` ${t.running}`}
        {layer.state === "waiting" && ` ${t.waiting}`}
      </p>
      <div className="with-side">
        <div className="table-box">
          <RowList label={t.rows}>
            <Rows items={lines} keyOf={keyOf} active={chosen ?? undefined}>
              {(one) => {
                const key = keyOf(one);
                const base = one.source ?? one.segment!;
                const field = writing === key && (
                  <Writing
                    label={isTranslation ? t.translated : t.said}
                    text={one.segment?.text ?? ""}
                    lang={view.layer.language}
                    onSave={(said) => save(one, said)}
                    onLeave={() => setWriting(null)}
                  />
                );
                return (
                  <SegmentRow
                    start={base.from}
                    speaker=""
                    tone={1}
                    lang={view.source?.language ?? view.layer.language}
                    translationLang={view.layer.language}
                    words={
                      base.words.length
                        ? base.words.map((word) => ({
                            text: word.text.trim(),
                            start: word.from,
                            confidence: word.confidence,
                          }))
                        : [{ text: base.text, start: base.from }]
                    }
                    state={stateOf(one)}
                    selected={line === one}
                    editing={(!isTranslation && field) || undefined}
                    translation={isTranslation ? field || (one.segment?.text ?? "") : undefined}
                    onSelect={() => {
                      setChosen(key);
                      if (writing && writing !== key) setWriting(null);
                    }}
                  />
                );
              }}
            </Rows>
          </RowList>
        </div>
        {line && (
          <Side
            key={keyOf(line)}
            line={line}
            view={view}
            layer={layer}
            onWrite={() => setWriting(keyOf(line))}
            onChange={change}
            onNext={() => move(1)}
          />
        )}
      </div>
      <Ready />
    </>
  );
}

function Side(props: {
  line: TextLine;
  view: TextView;
  layer: LayerView;
  onWrite: () => void;
  onChange: (change: Change) => Promise<unknown>;
  onNext: () => void;
}) {
  const { line, view, layer, onWrite, onChange, onNext } = props;
  const text = useText();
  const t = text.translation;
  const { library, run } = useDesk();
  const [note, setNote] = useState(line.segment?.note ?? "");
  const { segment, source } = line;
  const again = () =>
    run(async () => {
      await library.translateAgain(layer.id, source ? [source.id] : []);
    });
  const busy = layer.state === "running" || layer.state === "waiting";
  return (
    <div className="stack">
      {line.outdated && segment && (
        <Panel title={source ? t.changed : t.orphan} urgent>
          <p className="text-small">{source ? t.changedBody : t.orphanBody}</p>
          {source && segment.sourceText && (
            <p className="quiet text-small" lang={view.source?.language}>
              {fill(t.before, { text: segment.sourceText })}
            </p>
          )}
          <div className="cb-row">
            {source ? (
              <>
                <Button onClick={() => onChange({ what: "keep", ids: [segment.id] })}>{t.keep}</Button>
                <Button variant="strong" disabled={busy || segment.locked} onClick={again}>
                  {t.again}
                </Button>
              </>
            ) : (
              <Button variant="danger" onClick={() => onChange({ what: "remove", ids: [segment.id] })}>
                {t.remove}
              </Button>
            )}
          </div>
        </Panel>
      )}
      <Panel title={t.passage}>
        {segment ? (
          <>
            <div className="cb-row">
              <Button icon="edit" disabled={segment.locked} onClick={onWrite}>
                {t.write}
              </Button>
              <Button
                onClick={async () => {
                  await onChange({ what: "mark", ids: [segment.id], reviewed: !segment.reviewed });
                  if (!segment.reviewed) onNext();
                }}
              >
                {segment.reviewed ? t.unreview : t.review}
              </Button>
              <Button
                icon="lock"
                onClick={() => onChange({ what: "mark", ids: [segment.id], locked: !segment.locked, reviewed: true })}
              >
                {segment.locked ? t.unlock : t.lock}
              </Button>
            </div>
            {segment.locked && <p className="quiet text-small">{t.lockedHint}</p>}
            {view.source && !line.outdated && (
              <div>
                <Button icon="spark" disabled={busy || segment.locked} onClick={again}>
                  {t.again}
                </Button>
              </div>
            )}
          </>
        ) : (
          <>
            <p className="quiet text-small">{t.missing}</p>
            <div className="cb-row">
              <Button icon="edit" onClick={onWrite}>
                {t.write}
              </Button>
              <Button variant="strong" disabled={busy} onClick={again}>
                {t.translate}
              </Button>
            </div>
          </>
        )}
      </Panel>
      {line.terms.length > 0 && (
        <Panel title={t.terms} actions={<a href={hrefOf({ page: "glossaries" })}>{t.open}</a>}>
          <p className="quiet text-small">{t.termsHint}</p>
          <div className="chips">
            {line.terms.map((term) => (
              <Chip key={term.from} tone="warning">{`${term.from}: ${term.to}`}</Chip>
            ))}
          </div>
        </Panel>
      )}
      {segment && (
        <Panel title={t.note}>
          <TextArea
            label={t.note}
            hideLabel
            rows={2}
            value={note}
            onChange={(event) => setNote(event.target.value)}
            onBlur={() => note !== segment.note && void onChange({ what: "note", id: segment.id, note })}
          />
        </Panel>
      )}
      <p className="quiet text-small">{t.keys}</p>
    </div>
  );
}
