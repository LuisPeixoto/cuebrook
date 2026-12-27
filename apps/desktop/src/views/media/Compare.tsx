import {
  Button,
  Chip,
  DataTable,
  EmptyState,
  fill,
  IconButton,
  KeyValues,
  PageHeader,
  Panel,
  Progress,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useLanguage, useText } from "../../lib/i18n/index.tsx";
import { hrefOf } from "../../lib/router.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { MindSelect, useMinds, useSending } from "../Mind.tsx";
import { useEngineName } from "../Tasks.tsx";

/** The versions of a translation, passage by passage. What is picked goes to the version in use. */
export function Compare({ media, query }: { media: string; query: URLSearchParams }) {
  const text = useText();
  const t = text.compare;
  const words = useWords();
  const nameOf = useEngineName();
  const { library, run, live } = useDesk();
  const own = useLanguage();
  const second = useMinds();
  const third = useMinds();
  const sending = useSending();
  const tasks = useRead((library) => library.readTasks(), "tasks", "tasks").value;
  const language = query.get("language");
  const { value, problem } = useRead(
    async (library) => {
      const layers = (await library.readLayers(media)).filter((one) => one.kind === "translation");
      const wanted =
        language ?? layers.find((one) => layers.filter((two) => two.language === one.language).length > 1)?.language;
      const versions = layers.filter((one) => one.language === wanted && one.segments > 0);
      const project = (await library.readMedia(media)).project;
      return {
        language: wanted,
        versions,
        views: await Promise.all(versions.map((one) => library.readLayer(one.id))),
        crosses: await Promise.all(versions.map((one) => library.readCross(one.id))),
        uneven: wanted ? await library.readUneven(project, wanted) : [],
      };
    },
    `${media} ${language}`,
    "text",
    "library",
  );
  const [only, setOnly] = useState(true);
  const [turn, setTurn] = useState(0);
  if (!value) return <Reading problem={problem} />;
  const { versions, views, crosses, uneven } = value;
  if (!versions.length) {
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
  // With one version, what is worth looking at is what somebody would write in another way.
  const doubtful = base.filter((line) =>
    views.some((view, at) => {
      const seen = crosses[at]?.lines[textOf(view, line.source!.id)?.segment?.id ?? ""];
      return !!seen && (!!seen.better || (seen.grade !== null && seen.grade !== "high"));
    }),
  );
  const few = versions.length > 1 ? different : doubtful;
  const list = only && few.length ? few : base;
  const at = Math.min(turn, list.length - 1);
  const source = list[at].source!;
  const used = versions.findIndex((one) => one.chosen);
  const target = views[Math.max(0, used)];
  const mineNow = textOf(target, source.id)?.segment;
  const crossNow = crosses[views.indexOf(target)];
  const seenNow = crossNow?.lines[mineNow?.id ?? ""];
  const going = tasks?.find(
    (one) => one.kind === "cross" && one.layer === target.layer.id && ["waiting", "running"].includes(one.state),
  );
  const moving = going && live.tasks[going.id];
  const letters = target.lines.reduce(
    (sum, line) => sum + (line.source?.text.length ?? 0) + (line.segment?.text.length ?? 0),
    0,
  );
  const cross = () =>
    second.mind &&
    third.mind &&
    sending.ask([second.service, third.service], letters * 2, () => {
      const ask = { second: second.mind!, third: third.mind!, language: own };
      void run(() => library.crossReview(target.layer.id, ask));
    });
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
              {only ? t.every : fill(t.different, { count: few.length })}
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
          const seen = crosses[index]?.lines[line?.segment?.id ?? ""];
          return (
            <Panel key={view.layer.id} title={view.layer.name || nameOf(view.layer.engine)} urgent={view === target}>
              {view === target && (
                <span>
                  <Chip tone="accent">{t.inUse}</Chip>
                </span>
              )}
              <p className="text-transcript" lang={view.layer.language} dir="auto">
                {said ?? <span className="quiet">{text.languages.none}</span>}
              </p>
              <KeyValues
                items={[
                  { label: t.grade, value: seen?.grade ? t.grades[seen.grade] : t.notGraded },
                  {
                    label: t.terms,
                    value: line?.terms.length ? fill(t.lacking, { count: line.terms.length }) : t.respected,
                  },
                  ...(seen
                    ? [{ label: t.writing, value: seen.writing ? words.count(seen.writing, t.writings) : t.noWriting }]
                    : []),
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
      <div className="with-side">
        <Panel title={t.cross}>
          {going ? (
            <Progress label={t.crossing} value={moving ? (moving.done / moving.total) * 100 : 0} />
          ) : (
            <>
              <p className="quiet text-small">{t.crossHint}</p>
              {second.options.length ? (
                <div className="pair">
                  <MindSelect minds={second} label={t.second} />
                  <MindSelect minds={third} label={t.third} />
                </div>
              ) : (
                <MindSelect minds={second} />
              )}
              <span className="cb-row">
                <Button icon="spark" disabled={!second.mind || !third.mind} onClick={cross}>
                  {t.crossStart}
                </Button>
              </span>
            </>
          )}
          {seenNow && crossNow && (
            <DataTable
              caption={t.cross}
              rows={[0, 1, 2]}
              rowKey={String}
              minWidth={460}
              columns={[
                { id: "step", label: t.step, width: 20, render: (at) => t.steps[at] },
                {
                  id: "engine",
                  label: t.engine,
                  width: 30,
                  render: (at) => nameOf([target.layer.engine, crossNow.second, crossNow.third][at]),
                },
                {
                  id: "result",
                  label: t.result,
                  width: 50,
                  render: (at) => (
                    <span dir="auto">
                      {at === 0
                        ? seenNow.text
                        : at === 1
                          ? (seenNow.better ?? t.kept)
                          : seenNow.grade === "high"
                            ? t.keeps
                            : [seenNow.grade && t.grades[seenNow.grade], seenNow.note].filter(Boolean).join(": ")}
                    </span>
                  ),
                },
              ]}
            />
          )}
          {seenNow?.better && (
            <span className="cb-row">
              <Button
                variant="strong"
                disabled={mineNow?.locked}
                onClick={() =>
                  run(() =>
                    library.changeText(target.layer.id, { what: "write", id: mineNow!.id, text: seenNow.better! }),
                  )
                }
              >
                {t.useSecond}
              </Button>
              {seenNow.betterGrade && <Chip>{`${t.grade}: ${t.grades[seenNow.betterGrade]}`}</Chip>}
            </span>
          )}
          <p className="quiet text-small">{t.crossFair}</p>
        </Panel>
        <Panel title={t.uneven}>
          {uneven.length ? (
            <DataTable
              caption={t.uneven}
              rows={uneven.slice(0, 30)}
              rowKey={(one) => one.word}
              minWidth={280}
              columns={[
                { id: "word", label: t.word, width: 28, render: (one) => one.word },
                {
                  id: "ways",
                  label: t.ways,
                  width: 40,
                  render: (one) => one.ways.map(([word, times]) => `${word} ${words.number(times)}`).join(", "),
                },
                {
                  id: "unify",
                  label: "",
                  width: 32,
                  render: (one) => (
                    <Button
                      href={hrefOf(
                        { page: "media", media, step: "find" },
                        { q: one.ways[1][0], with: one.ways[0][0], in: "project", layer: target.layer.id },
                      )}
                    >
                      {t.unify}
                    </Button>
                  ),
                },
              ]}
            />
          ) : (
            <p className="quiet">{t.noUneven}</p>
          )}
          <p className="quiet text-small">{t.unevenHint}</p>
        </Panel>
      </div>
      {sending.dialog}
      <Panel title={t.all}>
        <DataTable
          caption={t.all}
          rows={views}
          rowKey={(view) => view.layer.id}
          columns={[
            {
              id: "name",
              label: text.history.engine,
              width: 30,
              render: (view) => view.layer.name || nameOf(view.layer.engine),
            },
            {
              id: "terms",
              label: t.terms,
              width: 26,
              render: (view) => {
                const lacking = view.lines.reduce((sum, line) => sum + line.terms.length, 0);
                return lacking ? fill(t.lacking, { count: lacking }) : t.respected;
              },
            },
            {
              id: "grade",
              label: t.grade,
              width: 20,
              render: (view) => {
                const seen = Object.values(crosses[views.indexOf(view)]?.lines ?? {});
                const low = seen.filter((one) => one.grade === "low").length;
                return seen.length ? `${words.number(((seen.length - low) * 100) / seen.length)}%` : t.notGraded;
              },
            },
            { id: "when", label: text.history.when, width: 24, render: (view) => words.when(view.layer.created) },
          ]}
        />
      </Panel>
      <Ready />
    </>
  );
}
