import { Button, Chip, DataTable, fill, KeyValues, Logo, Panel, Select, TextArea } from "@cuebrook/ui";
import { useState } from "react";
import { useText } from "../lib/i18n/index.tsx";
import { free } from "./ModelDetails.tsx";
import { notices, type Notice } from "../lib/plugins.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";

declare const __VERSION__: string;
const parts = [
  { id: "tauri", name: "Tauri", licence: "Apache 2.0, MIT" },
  { id: "react", name: "React", licence: "MIT" },
  { id: "ffmpeg", name: "FFmpeg 9.0.3", licence: "LGPL 2.1" },
  { id: "whisper", name: "whisper.cpp 1.9.6", licence: "MIT" },
  { id: "silero", name: "Silero VAD 6.2.0", licence: "MIT" },
  { id: "sqlite", name: "SQLite", licence: "Public domain" },
  { id: "llama", name: "llama.cpp 1.2.0", licence: "MIT" },
  { id: "cosmic", name: "cosmic-text, tiny-skia, krilla", licence: "MIT, Apache 2.0, BSD 3-Clause" },
  { id: "symphonia", name: "Symphonia, cpal", licence: "MPL 2.0, Apache 2.0" },
  { id: "sherpa", name: "sherpa-onnx 2.0.4, ONNX Runtime", licence: "Apache 2.0, MIT" },
  { id: "wasmi", name: "wasmi", licence: "MIT, Apache 2.0" },
  { id: "archivo", name: "Archivo", licence: "SIL Open Font License 1.1" },
  { id: "twemoji", name: "Twemoji, Mozilla", licence: "CC BY 4.0, Apache 2.0" },
] as const;

export function About() {
  const text = useText();
  const t = text.about;
  const models = useRead((library) => library.readModels(), "models").value;
  const { library, run } = useDesk();
  const [shown, setShown] = useState<Notice | null>(null);
  const licence = useRead((library) => (shown ? library.readLicence(shown) : Promise.resolve("")), `licence ${shown}`);
  const copy = () => run(() => navigator.clipboard.writeText(`Cuebrook ${__VERSION__}, ${navigator.userAgent}`));
  return (
    <>
      <Panel>
        <Logo size={64} />
        <p>{t.tagline}</p>
        <p className="quiet">
          {fill(t.version, { version: __VERSION__ })}. {t.openSource}.
        </p>
        <KeyValues
          items={[{ label: t.source, value: <span className="address">github.com/LuisPeixoto/cuebrook</span> }]}
        />
        <div className="cb-row">
          <Button onClick={() => run(() => library.openPage("source"))}>{t.source}</Button>
          <Button icon="copy" onClick={copy}>
            {t.copy}
          </Button>
        </div>
      </Panel>
      <Panel title={t.builtWith}>
        <DataTable
          caption={t.builtWith}
          rows={[...parts]}
          rowKey={(part) => part.id}
          columns={[
            { id: "name", label: t.component, width: 28, render: (part) => part.name },
            { id: "role", label: t.role, width: 40, render: (part) => t.roles[part.id] },
            { id: "licence", label: t.licence, width: 32, render: (part) => part.licence },
          ]}
        />
        <p className="quiet text-small">{t.ffmpeg}</p>
      </Panel>
      {models && (
        <Panel title={text.nav.models}>
          <DataTable
            caption={text.nav.models}
            rows={models.models}
            rowKey={(model) => model.id}
            columns={[
              { id: "name", label: text.models.model, width: 36, render: (model) => model.name },
              { id: "version", label: text.model.version, width: 22, render: (model) => model.version },
              { id: "licence", label: t.licence, width: 22, render: (model) => model.licence },
              {
                id: "commercial",
                label: t.commercial,
                width: 20,
                render: (model) => (
                  <Chip tone={free.includes(model.licence) ? "positive" : "warning"}>
                    {free.includes(model.licence) ? t.allowed : t.conditions}
                  </Chip>
                ),
              },
            ]}
          />
        </Panel>
      )}
      <Panel title={t.texts}>
        <p>{t.textsBody}</p>
        <Select
          label={t.which}
          value={shown ?? ""}
          onChange={(event) => setShown((event.target.value || null) as Notice | null)}
          options={[{ value: "", label: t.choose }, ...notices.map((id) => ({ value: id, label: t.notices[id] }))]}
        />
        {shown && licence.value && (
          <TextArea label={t.notices[shown]} hideLabel readOnly rows={18} lang="en" value={licence.value} />
        )}
      </Panel>
    </>
  );
}
