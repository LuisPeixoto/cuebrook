import { Button, DataTable, KeyValues, Panel } from "@cuebrook/ui";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

export function Privacy() {
  const text = useText();
  const t = text.privacy;
  const words = useWords();
  const { library, run } = useDesk();
  const { value: health, problem } = useRead((library) => library.readHealth(), "health");
  const connections = useRead((library) => library.readConnections(), "connections", "tasks", "models").value;
  if (!health) return <Reading problem={problem} />;
  const space = [
    { what: t.database, size: health.database },
    { what: t.working, size: health.working },
    { what: t.backups, size: health.backups },
    { what: t.logs, size: health.logs },
  ];
  return (
    <>
      <Panel title={t.connection}>
        <p>{t.noConnection}</p>
        <p className="quiet">{t.noTelemetry}</p>
        {!!connections?.length && (
          <DataTable
            caption={t.seen}
            dense
            rows={connections}
            rowKey={(one) => `${one.at} ${one.host}`}
            columns={[
              { id: "host", label: t.host, width: 36, render: (one) => <span className="path">{one.host}</span> },
              { id: "purpose", label: t.purpose, width: 34, render: (one) => t.purposes[one.purpose] },
              {
                id: "data",
                label: t.data,
                width: 30,
                render: (one) => (one.sent ? words.size(one.sent) : t.noData),
              },
            ]}
          />
        )}
      </Panel>
      <div className="settings-pair">
        <Panel title={t.folders}>
          <DataTable
            caption={t.folders}
            dense
            rows={health.folders}
            rowKey={(folder) => folder}
            empty={t.noFolders}
            columns={[
              { id: "folder", label: t.folder, width: 74, render: (folder) => <span className="path">{folder}</span> },
              { id: "access", label: t.access, width: 26, align: "end", render: () => t.reading },
            ]}
          />
          <p className="quiet text-small">{t.foldersHint}</p>
        </Panel>
        <Panel title={t.space}>
          <DataTable
            caption={t.space}
            dense
            rows={space}
            rowKey={(row) => row.what}
            columns={[
              { id: "what", label: t.what, width: 68, render: (row) => row.what },
              { id: "size", label: t.size, width: 32, align: "end", render: (row) => words.size(row.size) },
            ]}
          />
          <KeyValues items={[{ label: t.home, value: <span className="path">{health.home}</span> }]} />
          <div>
            <Button onClick={() => run(() => library.openFolder("home"))}>{t.openHome}</Button>
          </div>
        </Panel>
      </div>
      <Panel title={t.never}>
        <p>{t.neverBody}</p>
      </Panel>
      <Ready />
    </>
  );
}
