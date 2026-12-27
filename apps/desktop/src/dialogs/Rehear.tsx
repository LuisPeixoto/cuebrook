import { Button, Dialog, Notice, Select } from "@cuebrook/ui";
import { useState } from "react";
import { useSettings } from "../lib/desk-settings.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Layer, TranscribeOptions } from "../lib/library.ts";
import { hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { languageCodes, useWords } from "../lib/words.ts";

/** The models of this computer that can hear a passage, and the one that a person would expect. */
export function useEar() {
  const { settings } = useSettings();
  const view = useRead((library) => library.readModels(), "models", "models").value;
  const models = view?.models.filter((one) => one.kind === "speech" && one.state === "installed") ?? [];
  const model = [settings.model, view?.suggested].find((id) => models.some((one) => one.id === id)) ?? models[0]?.id;
  const options = (language: string | null, other?: string): TranscribeOptions => ({
    model: other ?? model ?? "",
    service: null,
    language: language && language.split("-")[0],
    prompt: "",
    beam: 5,
  });
  return { models, model, options, ready: !!view };
}

/** Hears passages again, with another model or in another language. */
export function Rehear({ layer, ids, onClose }: { layer: Layer; ids: string[]; onClose: () => void }) {
  const text = useText();
  const e = text.editor;
  const words = useWords();
  const { library, run } = useDesk();
  const ear = useEar();
  const [picked, setPicked] = useState<string>();
  const [language, setLanguage] = useState(layer.language.split("-")[0]);
  const start = async () => {
    if (await run(() => library.hearAgain(layer.id, ids, ear.options(language || null, picked)))) onClose();
  };
  return (
    <Dialog
      open
      onClose={onClose}
      title={e.rehear}
      actions={
        <>
          <Button onClick={onClose}>{text.common.cancel}</Button>
          {ear.ready && !ear.model ? (
            <Button variant="primary" href={hrefOf({ page: "models" })}>
              {text.nav.models}
            </Button>
          ) : (
            <Button variant="primary" icon="spark" disabled={!ear.model} onClick={start}>
              {e.rehearStart}
            </Button>
          )}
        </>
      }
    >
      <p>{e.rehearBody}</p>
      {ear.ready && !ear.model ? (
        <Notice tone="warning" title={text.failures["model-missing"]}>
          {e.noModel}
        </Notice>
      ) : (
        <div className="pair">
          <Select
            label={e.rehearModel}
            value={picked ?? ear.model ?? ""}
            onChange={(event) => setPicked(event.target.value)}
            options={ear.models.map((one) => ({ value: one.id, label: one.name }))}
          />
          <Select
            label={e.rehearLanguage}
            value={language}
            onChange={(event) => setLanguage(event.target.value)}
            options={[
              { value: "", label: e.detect },
              ...[...new Set(languageCodes.map((code) => code.split("-")[0]))].map((code) => ({
                value: code,
                label: words.language(code),
              })),
            ]}
          />
        </div>
      )}
    </Dialog>
  );
}
