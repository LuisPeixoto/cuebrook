import { Button, Chip, DataTable, EmptyState, fill, IconButton, KeyValues, PageHeader, Panel } from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import { hrefOf } from "../../lib/router.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { useEngineName } from "../Tasks.tsx";

/** The versions of a translation, passage by passage. What is picked goes to the version in use. */
export function Compare({ media, query }: { media: string; query: URLSearchParams }) {
  const text = useText();
  const t = text.compare;
  const words = useWords();
  const nameOf = useEngineName();
  const { library, run } = useDesk();
  const language = query.get("language");
  const { value, problem } = useRead(
    async (library) => {
      const layers = (await library.readLayers(media)).filter((one) => one.kind === "translation");
      const wanted =
        language ?? layers.find((one) => layers.filter((two) => two.language === one.language).length > 1)?.language;
      const versions = layers.filter((one) => one.language === wanted && one.segments > 0);
      return { language: wanted, versions, views: await Promise.all(versions.map((one) => library.readLayer(one.id))) };
    },
    `${media} ${language}`,
    "text",
    "library",
  );
  const [only, setOnly] = useState(true);
  const [turn, setTurn] = useState(0);
  if (!value) return <Reading problem={problem} />;
  const { versions, views } = value;
  if (versions.length < 2) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{t.title}</h1>
        <EmptyState
          title={t.empty}
          actions={
            <Button variant="primary" href={hrefOf({ page: "translate", media })}>
              {text.translation.new}
            </Button>
          }
        >
          {t.emptyBody}
        </EmptyState>
        <Ready />
      </div>
    );
  }
  const base = views[0].lines.filter((line) => line.source);
  const textOf = (view: (typeof views)[number], id: string) =>
    view.lines.find((line) => line.source?.id === id) ?? null;
  const plain = (said: string | undefined) =>
    (said ?? "")
      .toLowerCase()
      .replace(/[^\p{L}\p{N}]+/gu, " ")
      .trim();
  const different = base.filter(
    (line) => new Set(views.map((view) => plain(textOf(view, line.source!.id)?.segment?.text))).size > 1,
  );
  const list = only && different.length ? different : base;
  const at = Math.min(turn, list.length - 1);
  const source = list[at].source!;
  const used = versions.findIndex((one) => one.chosen);
  const target = views[Math.max(0, used)];
  const use = (from: (typeof views)[number]) =>
    run(async () => {
      const [mine, theirs] = [textOf(target, source.id)?.segment, textOf(from, source.id)?.segment];
      if (!theirs) return;
      if (mine) await library.changeText(target.layer.id, { what: "write", id: mine.id, text: theirs.text });
      else
        await library.changeText(target.layer.id, {
          what: "insert",
          from: source.from,
          to: source.to,
          text: theirs.text,
          source: source.id,
        });
    });
  return (
    <>
      <PageHeader
        title={t.title}
        description={fill(t.description, {
          at: at + 1,
          total: list.length,
          language: words.language(value.language!),
        })}
        actions={
          <>
            <IconButton
              icon="prev"
              label={text.languages.previous}
              disabled={at === 0}
              onClick={() => setTurn(at - 1)}
            />
            <IconButton
              icon="next"
              label={text.languages.next}
              disabled={at === list.length - 1}
              onClick={() => setTurn(at + 1)}
            />
            <Button onClick={() => (setOnly(!only), setTurn(0))}>
              {only ? t.every : fill(t.different, { count: different.length })}
            </Button>
          </>
        }
      />
      <Panel title={t.original}>
        <p className="text-transcript" lang={views[0].source?.language} dir="auto">
          {source.text}
        </p>
      </Panel>
      <div className="thirds">
        {views.map((view, index) => {
          const line = textOf(view, source.id);
          const said = line?.segment?.text;
          const mine = textOf(target, source.id)?.segment?.text;
          return (
            <Panel key={view.layer.id} title={view.layer.name || nameOf(view.layer.engine)} urgent={view === target}>
              {view === target && <Chip tone="accent">{t.inUse}</Chip>}
              <p className="text-transcript" lang={view.layer.language} dir="auto">
                {said ?? <span className="quiet">{text.languages.none}</span>}
              </p>
              <KeyValues
                items={[
                  {
                    label: t.terms,
                    value: line?.terms.length ? fill(t.lacking, { count: line.terms.length }) : t.respected,
                  },
                ]}
              />
              {view !== target && (
                <Button
                  disabled={!said || said === mine || textOf(target, source.id)?.segment?.locked}
                  onClick={() => use(view)}
                >
                  {said === mine ? t.same : t.use}
                </Button>
              )}
              {view !== target && (
                <Button variant="quiet" onClick={() => run(() => library.chooseLayer(versions[index].id))}>
                  {t.choose}
                </Button>
              )}
            </Panel>
          );
        })}
      </div>
      <Panel title={t.all}>
        <DataTable
          caption={t.all}
          rows={views}
          rowKey={(view) => view.layer.id}
          columns={[
            {
              id: "name",
              label: text.history.engine,
              width: 40,
              render: (view) => view.layer.name || nameOf(view.layer.engine),
            },
            {
              id: "terms",
              label: t.terms,
              width: 30,
              render: (view) => {
                const lacking = view.lines.reduce((sum, line) => sum + line.terms.length, 0);
                return lacking ? fill(t.lacking, { count: lacking }) : t.respected;
              },
            },
            { id: "when", label: text.history.when, width: 30, render: (view) => words.when(view.layer.created) },
          ]}
        />
      </Panel>
      <Ready />
    </>
  );
}
