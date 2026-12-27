import {
  Button,
  Chip,
  EmptyState,
  fill,
  formatTime,
  PageHeader,
  Panel,
  Segmented,
  Select,
  TextChange,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { diff } from "../../lib/diff.ts";
import { useText } from "../../lib/i18n/index.tsx";
import type { Edit } from "../../lib/library.ts";
import { hrefOf } from "../../lib/router.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { useEngineName } from "../Tasks.tsx";

const DAY = 86_400_000;
const RAW = "raw";

/** Every change of a text, what each one did, and the way back to any of them. */
export function Changes({ media, query }: { media: string; query: URLSearchParams }) {
  const text = useText();
  const t = text.changes;
  const words = useWords();
  const { library, run } = useDesk();
  const nameOf = useEngineName();
  const main = useRead((library) => library.mainLayer(media), `main ${media}`, "library", "tasks");
  const layer = query.get("layer") ?? main.value;
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library").value;
  const layers = useRead((library) => library.readLayers(media), `layers ${media}`, "library").value;
  const edits = useRead(
    async (library) => (layer ? library.readEdits(layer) : []),
    `edits ${layer}`,
    "text",
    "library",
  );
  const [before, setBefore] = useState(RAW);
  const [after, setAfter] = useState("now");
  const [view, setView] = useState("side");
  const [chosen, setChosen] = useState<string | null>(null);
  const [said, setSaid] = useState("");
  const [today] = useState(() => new Date().setHours(0, 0, 0, 0));
  const number = (value: string) => (value === RAW || value === "now" ? null : Number(value));
  const changes = useRead(
    async (library) => (layer ? library.readDifferences(layer, number(before), number(after)) : []),
    `differences ${layer} ${before} ${after}`,
    "text",
  ).value;
  if (!edits.value || !file || main.value === undefined) return <Reading problem={edits.problem ?? main.problem} />;
  const engine = layers?.find((one) => one.id === layer);
  const step = engine?.kind === "translation" ? "translation" : "transcript";
  const back = (
    <Button href={hrefOf({ page: "media", media, step }, step === "translation" && layer ? { layer } : {})}>
      {t.back}
    </Button>
  );
  const list = edits.value;
  if (!layer || !list.length) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{t.title}</h1>
        <EmptyState title={t.empty} actions={back}>
          {t.emptyBody}
        </EmptyState>
        <Ready />
      </div>
    );
  }
  const whatOf = (edit: Edit) => t.what[edit.what as keyof typeof t.what] ?? t.what.other;
  const where = (edit: Edit) => {
    const all = edit.after.length ? edit.after : edit.before;
    return [all.length && formatTime(all[0].from), all.length > 1 && words.count(all.length, text.editor.passages)]
      .filter(Boolean)
      .join(", ");
  };
  const dayOf = (at: number) => {
    const day = Math.round((today - new Date(at).setHours(0, 0, 0, 0)) / DAY);
    return day === 0 ? t.today : day === 1 ? t.yesterday : words.date(at);
  };
  const clock = (at: number) =>
    new Date(at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });
  const days = [...new Set(list.map((edit) => dayOf(edit.at)))];
  const done = list.filter((edit) => !edit.undone);
  const versions = done.map((edit) => ({
    value: String(edit.id),
    label: `${dayOf(edit.at)}, ${clock(edit.at)}: ${whatOf(edit)}`,
  }));
  /** Shows what one change did: how it was right before it, and right after. */
  const show = (edit: Edit) => {
    if (edit.undone) return;
    const at = done.indexOf(edit);
    setAfter(String(edit.id));
    setBefore(done[at + 1] ? String(done[at + 1].id) : RAW);
    setChosen(null);
    setSaid("");
  };
  const restore = (only: string | null) =>
    run(async () => {
      await library.restoreText(layer, number(before), only);
      setSaid(t.restored);
    });
  const selected = changes?.find((one) => one.id === chosen) ?? changes?.[0];
  return (
    <>
      <PageHeader
        title={t.title}
        description={fill(t.description, { name: file.name, changes: words.count(list.length, t.count) })}
        actions={back}
      />
      <div className="with-side side-first">
        <Panel>
          <div className="edits">
            {days.map((day) => (
              <section key={day}>
                <h2 className="text-strong">{day}</h2>
                {list
                  .filter((edit) => dayOf(edit.at) === day)
                  .map((edit) => (
                    <button
                      key={edit.id}
                      type="button"
                      aria-current={String(edit.id) === after || undefined}
                      disabled={edit.undone}
                      onClick={() => show(edit)}
                    >
                      <time>{clock(edit.at)}</time>
                      <span className="stacked">
                        <strong>{whatOf(edit)}</strong>
                        <small className="quiet">{edit.undone ? t.undone : where(edit)}</small>
                      </span>
                    </button>
                  ))}
              </section>
            ))}
            {engine && (
              <button type="button" onClick={() => (setBefore(RAW), setAfter("now"))}>
                <time>{clock(engine.created)}</time>
                <span className="stacked">
                  <strong>{engine.kind === "translation" ? nameOf(engine.engine) : t.raw}</strong>
                  <small className="quiet">{engine.kind === "translation" ? text.languages.original : t.rawHint}</small>
                </span>
              </button>
            )}
          </div>
        </Panel>
        <Panel
          title={t.compare}
          actions={
            <Segmented
              label={t.view}
              value={view}
              onChange={setView}
              options={[
                { value: "side", label: t.side },
                { value: "inline", label: t.inline },
              ]}
            />
          }
        >
          <div className="pair">
            <Select
              label={t.before}
              value={before}
              onChange={(event) => setBefore(event.target.value)}
              options={[...versions, { value: RAW, label: t.raw }]}
            />
            <Select
              label={t.after}
              value={after}
              onChange={(event) => setAfter(event.target.value)}
              options={[{ value: "now", label: t.now }, ...versions]}
            />
          </div>
          {changes?.length === 0 && <EmptyState title={t.same}>{t.sameBody}</EmptyState>}
          <div className="differences">
            {changes?.slice(0, 300).map((one) => {
              const pieces = diff(one.before ?? "", one.after ?? "");
              const side = (without: "in" | "out", empty: boolean) => (
                <p className="text-transcript" dir="auto">
                  {empty && <span className="quiet">{t.noText}</span>}
                  {pieces
                    .filter((piece) => piece.kind !== without)
                    .map((piece, at) =>
                      piece.kind === "same" ? (
                        <span key={at}>{piece.text}</span>
                      ) : (
                        <TextChange
                          key={at}
                          before={piece.kind === "out" ? piece.text : undefined}
                          after={piece.kind === "in" ? piece.text : undefined}
                        />
                      ),
                    )}
                </p>
              );
              return (
                <button
                  key={one.id}
                  type="button"
                  aria-pressed={one === selected}
                  data-view={view}
                  onClick={() => setChosen(one.id)}
                >
                  <time>{formatTime(one.from)}</time>
                  {view === "side" ? (
                    <>
                      {side("in", one.before === null)}
                      {side("out", one.after === null)}
                    </>
                  ) : (
                    <p className="text-transcript" dir="auto">
                      {pieces.map((piece, at) =>
                        piece.kind === "same" ? (
                          <span key={at}>{piece.text}</span>
                        ) : (
                          <TextChange
                            key={at}
                            before={piece.kind === "out" ? piece.text : undefined}
                            after={piece.kind === "in" ? piece.text : undefined}
                          />
                        ),
                      )}
                    </p>
                  )}
                </button>
              );
            })}
          </div>
          <div className="line">
            <span className="cb-row">
              <Chip tone="positive">{t.kept}</Chip>
              <span role="status" className="quiet text-small">
                {said}
              </span>
            </span>
            <span className="cb-row">
              <Button disabled={!selected} onClick={() => restore(selected!.id)}>
                {t.restoreOne}
              </Button>
              <Button variant="strong" onClick={() => restore(null)}>
                {t.restore}
              </Button>
            </span>
          </div>
        </Panel>
      </div>
      <Ready />
    </>
  );
}
