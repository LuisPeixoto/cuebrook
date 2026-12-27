import { Button, Chip, DataTable, fill, formatTime, IconButton, PageHeader, Panel, Progress } from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { ExportText } from "../../dialogs/ExportText.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { LayerView } from "../../lib/library.ts";
import { go, hrefOf } from "../../lib/router.ts";
import { useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";

type State = "running" | "waiting" | "failed" | "approved" | "review" | "missing";
export function languageState(one: LayerView): State {
  if (one.state === "running") return "running";
  if (one.state === "waiting" || one.state === "paused") return "waiting";
  if (one.state === "failed") return "failed";
  if (one.missing) return "missing";
  return one.segments > 0 && one.reviewed === one.segments && !one.outdated ? "approved" : "review";
}
const tones = {
  running: "info",
  waiting: "neutral",
  failed: "negative",
  approved: "positive",
  review: "warning",
  missing: "warning",
} as const;

export function Languages({ media }: { media: string }) {
  const text = useText();
  const t = text.languages;
  const words = useWords();
  const { value: layers, problem } = useRead(
    (library) => library.readLayers(media),
    media,
    "library",
    "tasks",
    "text",
    "passage",
  );
  const captions = useRead((library) => library.captionStates(media), `captions ${media}`, "library", "text").value;
  const [exporting, setExporting] = useState<LayerView | null>(null);
  if (!layers) return <Reading problem={problem} />;
  const original = layers.find((one) => one.kind === "transcript" && one.chosen);
  const shown = layers.filter((one) => one.chosen && one.kind !== "subtitles");
  const nameOf = (one: LayerView) =>
    one === original
      ? fill(t.original, {
          language: one.language === "und" ? text.task.unknownLanguage : words.language(one.language),
        })
      : words.language(one.language);
  const edit = (one: LayerView) =>
    go({ page: "media", media, step: one.source ? "translation" : "transcript" }, one.source ? { layer: one.id } : {});
  return (
    <>
      <PageHeader
        title={text.steps.languages}
        description={t.description}
        actions={
          <Button icon="plus" variant="primary" href={hrefOf({ page: "translate", media })}>
            {t.add}
          </Button>
        }
      />
      <div className="table-box">
        <DataTable
          caption={text.steps.languages}
          minWidth={900}
          rows={shown}
          rowKey={(one) => one.id}
          columns={[
            { id: "language", label: text.translation.language, width: 22, render: nameOf },
            {
              id: "reviewed",
              label: t.reviewed,
              width: 20,
              render: (one) => {
                const percent = one.segments ? Math.floor((one.reviewed / one.segments) * 100) : 0;
                return <Progress size="sm" hideLabel label={nameOf(one)} value={percent} hint={`${percent}%`} />;
              },
            },
            {
              id: "outdated",
              label: t.outdated,
              width: 12,
              align: "end",
              render: (one) => (one.source ? words.number(one.outdated) : ""),
            },
            {
              id: "captions",
              label: text.steps.captions,
              width: 18,
              render: (one) => {
                const state = captions?.find((item) => item.text === one.id);
                if (!state) return "";
                return (
                  <a href={hrefOf({ page: "media", media, step: "captions" }, { language: one.language })}>
                    {!state.layer
                      ? t.makeCaptions
                      : state.warnings
                        ? words.count(state.warnings, text.check.warnings)
                        : text.captions.noWarnings}
                  </a>
                );
              },
            },
            {
              id: "state",
              label: text.tasks.state,
              width: 16,
              render: (one) => <Chip tone={tones[languageState(one)]}>{t.states[languageState(one)]}</Chip>,
            },
            {
              id: "actions",
              label: "",
              width: 12,
              align: "end",
              render: (one) => (
                <span className="cb-row">
                  <IconButton icon="edit" label={fill(t.edit, { name: nameOf(one) })} onClick={() => edit(one)} />
                  <IconButton
                    icon="up"
                    label={fill(t.export, { name: nameOf(one) })}
                    disabled={!one.segments}
                    onClick={() => setExporting(one)}
                  />
                </span>
              ),
            },
          ]}
        />
      </div>
      {original && original.segments > 0 && <Moment original={original} layers={shown} nameOf={nameOf} />}
      {exporting && (
        <ExportText
          layer={exporting}
          original={exporting.source ? original : undefined}
          onClose={() => setExporting(null)}
        />
      )}
      <Ready />
    </>
  );
}

/** The same passage in every language, to compare them at a glance. */
function Moment(props: { original: LayerView; layers: LayerView[]; nameOf: (one: LayerView) => string }) {
  const { original, layers, nameOf } = props;
  const text = useText();
  const t = text.languages;
  const [at, setAt] = useState(0);
  const views = useRead(
    async (library) => Promise.all(layers.map((one) => library.readLayer(one.id))),
    layers.map((one) => one.id).join(" "),
    "text",
    "passage",
  ).value;
  if (!views) return null;
  const lines = views.find((one) => one.layer.id === original.id)?.lines ?? [];
  const now = lines[at]?.segment;
  if (!now) return null;
  return (
    <Panel
      title={t.moment}
      actions={
        <>
          <IconButton icon="prev" label={t.previous} disabled={at === 0} onClick={() => setAt(at - 1)} />
          <strong>{formatTime(now.from)}</strong>
          <IconButton icon="next" label={t.next} disabled={at === lines.length - 1} onClick={() => setAt(at + 1)} />
        </>
      }
    >
      <div className="moments">
        {views.map((view, index) => {
          const found =
            view.layer.id === original.id ? now : view.lines.find((line) => line.source?.id === now.id)?.segment;
          return (
            <div key={view.layer.id}>
              <span className="quiet text-small">{nameOf(layers[index])}</span>
              <p className="text-transcript" lang={view.layer.language} dir="auto">
                {found?.text ?? <span className="quiet">{t.none}</span>}
              </p>
            </div>
          );
        })}
      </div>
    </Panel>
  );
}
