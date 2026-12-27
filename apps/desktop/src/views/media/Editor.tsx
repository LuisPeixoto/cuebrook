import { Button, EmptyState, fill, Select } from "@cuebrook/ui";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { LayerView } from "../../lib/library.ts";
import { go, hrefOf } from "../../lib/router.ts";
import { useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { useEngineName } from "../Tasks.tsx";
import { TextEditor } from "./TextEditor.tsx";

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
      query={query}
      tools={
        <>
          <Select
            label={t.language}
            hideLabel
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
            hideLabel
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
export function TranscriptEditor({ media, query }: { media: string; query: URLSearchParams }) {
  const text = useText();
  const t = text.translation;
  const { value: layers, problem } = useRead((library) => library.readLayers(media), media, "library", "tasks", "text");
  const main = useRead((library) => library.mainLayer(media), `main ${media}`, "library", "tasks").value;
  if (!layers || main === undefined) return <Reading problem={problem} />;
  // A result of the search can be in a text that is not the main one.
  const layer = layers.find((one) => one.id === query.get("layer")) ?? layers.find((one) => one.id === main);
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
      query={query}
      tools={
        <Button icon="globe" href={hrefOf({ page: "translate", media })}>
          {t.new}
        </Button>
      }
    />
  );
}
