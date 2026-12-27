import {
  Button,
  Chip,
  DataTable,
  EmptyState,
  fill,
  formatTime,
  KeyValues,
  Notice,
  PageHeader,
  Panel,
  Segmented,
  Select,
  type Column,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { Dispute, ResultView } from "../../lib/library.ts";
import { hrefOf } from "../../lib/router.ts";
import { useSound } from "../../lib/sound.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { useEngineName } from "../Tasks.tsx";

const SHOWN = 200;
type Filter = "all" | "name" | "number" | "open";

/** Transcripts of the same sound side by side. The choices go to the one that is in use. */
export function Results({ media }: { media: string }) {
  const text = useText();
  const t = text.results;
  const words = useWords();
  const engine = useEngineName();
  const { library, run } = useDesk();
  const sound = useSound(media);
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library").value;
  const { value, problem } = useRead(
    async (library) => {
      const texts = (await library.readLayers(media)).filter((one) => one.kind === "transcript" && one.segments > 0);
      // The one in use is the first, because it is the one that changes. Then the newest ones.
      const layers = [...texts.filter((one) => one.chosen), ...texts.filter((one) => !one.chosen).reverse()]
        .slice(0, 4)
        .map((one) => one.id);
      return { layers, found: layers.length > 1 ? await library.compareTranscripts(media, layers) : null };
    },
    `results ${media}`,
    "text",
    "library",
  );
  const [filter, setFilter] = useState<Filter>("all");
  const [choices, setChoices] = useState<Record<number, number>>({});
  const [last, setLast] = useState<number | null>(null);
  const [used, setUsed] = useState(0);
  if (!value || !file) return <Reading problem={problem} />;
  const add = (
    <Button icon="plus" href={hrefOf({ page: "transcribe" }, { project: file.project, media })}>
      {t.add}
    </Button>
  );
  const { layers, found } = value;
  if (!found) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{t.title}</h1>
        <EmptyState title={t.empty} actions={add}>
          {t.emptyBody}
        </EmptyState>
        <Ready />
      </div>
    );
  }
  const { results, disputes } = found;
  const nameOf = (one: ResultView) =>
    [one.service && engine(one.service), engine(one.model)].filter(Boolean).join(", ");
  const all = disputes.map((dispute, at) => ({ dispute, at }));
  const list = all.filter(
    ({ dispute }) => filter === "all" || (filter === "open" ? dispute.most === null : dispute.matter === filter),
  );
  const picked = Object.entries(choices).filter(([, result]) => result > 0);
  const settle = async () => {
    const count = await run(() =>
      library.settleTranscripts(
        media,
        layers,
        picked.map(([place, result]) => [Number(place), result]),
      ),
    );
    if (count === undefined) return;
    setChoices({});
    setUsed(count);
  };
  const listen = (one: Dispute) => sound.play(Math.max(0, one.from - 1500), one.to + 1000);
  const columns: Column<(typeof all)[number]>[] = [
    { id: "time", label: t.time, width: 12, render: ({ dispute }) => formatTime(dispute.from) },
    ...results.map((one, index) => ({
      id: one.layer,
      label: nameOf(one),
      width: 70 / results.length,
      render: ({ dispute }: (typeof all)[number]) =>
        dispute.said[index] ? (
          <span lang={one.language} dir="auto">
            {dispute.before} <mark>{dispute.said[index]}</mark>
          </span>
        ) : (
          <span className="quiet">{t.nothing}</span>
        ),
    })),
    {
      id: "choice",
      label: t.choice,
      width: 18,
      render: ({ at }) => (
        <Select
          label={t.choice}
          hideLabel
          value={String(choices[at] ?? 0)}
          onChange={(event) => {
            setLast(at);
            setChoices({ ...choices, [at]: Number(event.target.value) });
          }}
          options={results.map((_, index) => ({
            value: String(index),
            label: fill(t.number, { count: index + 1 }),
          }))}
        />
      ),
    },
  ];
  return (
    <>
      <PageHeader
        title={t.title}
        description={fill(t.description, {
          name: file.name,
          results: words.count(results.length, t.results),
          disputes: words.count(disputes.length, t.disputes),
        })}
        actions={
          <>
            {add}
            <Button variant="primary" disabled={!picked.length} onClick={() => void settle()}>
              {t.use}
            </Button>
          </>
        }
      />
      {used > 0 && (
        <Notice
          tone="positive"
          title={words.count(used, t.used)}
          actions={<Button onClick={() => setUsed(0)}>{text.problems.close}</Button>}
        />
      )}
      <div className="tiles">
        {results.map((one) => (
          <Panel key={one.layer} title={nameOf(one)}>
            {one.chosen && (
              <span>
                <Chip tone="accent">{t.inUse}</Chip>
              </span>
            )}
            <KeyValues
              items={[
                { label: t.took, value: one.took === null ? t.unknown : words.duration(one.took) },
                { label: t.sure, value: one.sure === null ? t.unknown : `${words.number(one.sure * 100)}%` },
                { label: t.alone, value: words.number(one.alone) },
                ...(found.names
                  ? [{ label: t.names, value: fill(t.namesOf, { count: one.names, total: found.names }) }]
                  : []),
              ]}
            />
          </Panel>
        ))}
      </div>
      <Panel
        title={t.alone}
        actions={
          <Segmented
            label={t.which}
            value={filter}
            onChange={(value) => setFilter(value as Filter)}
            options={(["all", "name", "number", "open"] as const).map((value) => ({ value, label: t.filters[value] }))}
          />
        }
      >
        <DataTable
          caption={t.alone}
          rows={list.slice(0, SHOWN)}
          rowKey={(row) => String(row.at)}
          empty={t.same}
          minWidth={820}
          columns={columns}
        />
        {list.length > SHOWN && <p className="quiet text-small">{fill(t.more, { count: SHOWN })}</p>}
        <div className="line">
          {results.length > 2 ? <Chip tone="warning">{t.hint}</Chip> : <span />}
          <span className="cb-row">
            {results.length > 2 && (
              <Button
                onClick={() =>
                  setChoices(
                    Object.fromEntries(all.flatMap(({ dispute, at }) => (dispute.most ? [[at, dispute.most]] : []))),
                  )
                }
              >
                {t.acceptMost}
              </Button>
            )}
            <Button
              icon="play"
              disabled={!list.length}
              onClick={() => listen((all.find((one) => one.at === last) ?? list[0]).dispute)}
            >
              {t.listen}
            </Button>
          </span>
        </div>
      </Panel>
      <Ready />
    </>
  );
}
