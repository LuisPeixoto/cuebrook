import { DataTable, fill, KeyValues, Logo, Panel } from "@cuebrook/ui";
import { useText } from "../lib/i18n/index.tsx";

declare const __VERSION__: string;
const parts = [
  { id: "tauri", name: "Tauri", licence: "Apache 2.0, MIT" },
  { id: "react", name: "React", licence: "MIT" },
  { id: "ffmpeg", name: "FFmpeg 9.0.3", licence: "LGPL 2.1" },
  { id: "sqlite", name: "SQLite", licence: "Public domain" },
  { id: "archivo", name: "Archivo", licence: "SIL Open Font License 1.1" },
] as const;

export function About() {
  const t = useText().about;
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
    </>
  );
}
