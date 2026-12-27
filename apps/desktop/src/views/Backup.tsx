import {
  Button,
  Checkbox,
  Chip,
  DataTable,
  Dialog,
  EmptyState,
  fill,
  PageHeader,
  Panel,
  RadioCards,
  Select,
  Toggle,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { BringVault, useNewPassword } from "../dialogs/PasswordDialogs.tsx";
import { useText } from "../lib/i18n/index.tsx";
import { problemOf, type Arrived, type Backups, type Contents } from "../lib/library.ts";
import { hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

/** Copies of everything in a folder of the person, and projects that go to another computer as one file. */
export function Backup({ query }: { query: URLSearchParams }) {
  const text = useText();
  const t = text.backup;
  const words = useWords();
  const { library, run } = useDesk();
  const backups = useRead((library) => library.readBackups(), "backups", "library");
  const projects = useRead((library) => library.read(), "library").value?.projects;
  const [restoring, setRestoring] = useState<Backups["list"][number] | null>(null);
  const [busy, setBusy] = useState<"backup" | "restore" | "share" | "bring" | null>(null);
  const [said, setSaid] = useState("");
  const [arrived, setArrived] = useState<Arrived | null>(null);
  const [asked, setProject] = useState(query.get("project"));
  const [contents, setContents] = useState<Contents>("sound");
  const [guarded, setGuarded] = useState(false);
  const [asksPassword, setAsksPassword] = useState(false);
  const fresh = useNewPassword();
  const open = projects?.filter((one) => one.shelf.shelf !== "bin") ?? [];
  const project = open.find((one) => one.id === asked) ?? open[0];
  const sizes = useRead(
    async (library) => (project ? library.shareSizes(project.id) : null),
    `sizes ${project?.id}`,
    "library",
  ).value;
  if (!backups.value || !projects) return <Reading problem={backups.problem} />;
  const { plan, list } = backups.value;
  const does = async <T,>(what: NonNullable<typeof busy>, work: () => Promise<T>) => {
    setBusy(what);
    const answer = await run(work);
    setBusy(null);
    backups.again();
    return answer;
  };
  const choose = () => run(async () => (await library.chooseBackupFolder(t.folder)) && backups.again());
  const backUp = async () => {
    const name = await does("backup", () => library.backUp());
    if (name) setSaid(fill(t.made, { name }));
  };
  const share = async () => {
    const made = await does("share", () =>
      library.shareProject(project!.id, contents, guarded ? fresh.password : null, t.share),
    );
    if (made) setSaid(t.created);
  };
  const bring = async () => {
    setBusy("bring");
    try {
      const answer = await library.bringProject(t.bring, t.originals, null);
      if (answer) setArrived(answer);
    } catch (error) {
      if (problemOf(error).code === "password-needed") setAsksPassword(true);
      else await run(() => Promise.reject(error));
    }
    setBusy(null);
  };
  return (
    <>
      <PageHeader title={t.title} description={t.description} />
      <p role="status" className="quiet text-small">
        {said}
      </p>
      <div className="settings-pair">
        <Panel title={t.automatic}>
          <Toggle
            label={t.daily}
            hint={t.dailyHint}
            checked={plan.daily}
            disabled={!plan.folder}
            onChange={(daily) => run(async () => (await library.setBackupPlan(daily, plan.keep), backups.again()))}
          />
          <div className="line">
            <span className="stacked">
              <strong>{t.folder}</strong>
              <span className="path quiet">{plan.folder ?? t.noFolder}</span>
            </span>
            <Button icon="folder" onClick={choose}>
              {t.chooseFolder}
            </Button>
          </div>
          <Select
            label={t.keep}
            value={String(plan.keep)}
            onChange={(event) =>
              run(async () => (await library.setBackupPlan(plan.daily, Number(event.target.value)), backups.again()))
            }
            options={[...new Set([3, 7, 14, 30, 90, plan.keep])]
              .sort((a, b) => a - b)
              .map((value) => ({ value: String(value), label: words.count(value, t.backups) }))}
          />
          <p className="quiet text-small">{t.includes}</p>
          <DataTable
            caption={t.backup}
            dense
            rows={list}
            rowKey={(one) => one.name}
            empty={t.none}
            columns={[
              { id: "at", label: t.backup, width: 50, render: (one) => words.exact(one.at) },
              { id: "size", label: t.size, width: 22, align: "end", render: (one) => words.size(one.size) },
              {
                id: "go",
                label: "",
                width: 28,
                align: "end",
                render: (one) => <Button onClick={() => setRestoring(one)}>{t.restore}</Button>,
              },
            ]}
          />
          <div>
            <Button variant="strong" busy={busy === "backup"} disabled={!plan.folder} onClick={backUp}>
              {t.now}
            </Button>
          </div>
        </Panel>
        <div className="stack">
          <Panel title={t.share}>
            {project ? (
              <>
                <Select
                  label={t.project}
                  value={project.id}
                  onChange={(event) => setProject(event.target.value)}
                  options={open.map((one) => ({ value: one.id, label: one.name }))}
                />
                <RadioCards
                  label={t.contents}
                  value={contents}
                  onChange={(value) => setContents(value as Contents)}
                  options={(["texts", "sound", "everything"] as const).map((value) => ({
                    value,
                    label: t[value],
                    hint: sizes ? fill(t[`${value}Hint`], { size: words.size(sizes[value]) }) : "",
                  }))}
                />
                <Checkbox label={text.vault.withPassword} checked={guarded} onChange={setGuarded} />
                {guarded && fresh.fields}
                <div className="line">
                  <strong className="path">{fill(t.fileName, { name: project.name })}</strong>
                  <Button variant="primary" busy={busy === "share"} disabled={guarded && !fresh.good} onClick={share}>
                    {t.create}
                  </Button>
                </div>
              </>
            ) : (
              <EmptyState title={text.nav.projects} />
            )}
          </Panel>
          <Panel title={t.bring}>
            <p className="quiet">{t.pickHint}</p>
            <div>
              <Button icon="down" busy={busy === "bring"} onClick={bring}>
                {t.pick}
              </Button>
            </div>
          </Panel>
          {arrived && (
            <Panel title={t.last}>
              <div className="line">
                <p>
                  {fill(arrived.converted ? t.converted : t.arrived, {
                    name: arrived.name,
                    media: words.count(arrived.media, text.counts.media),
                  })}
                </p>
                <Button href={hrefOf({ page: "project", project: arrived.project })}>{t.openProject}</Button>
              </div>
              <div>
                <Chip tone="positive">{text.backup.bring}</Chip>
              </div>
            </Panel>
          )}
        </div>
      </div>
      {asksPassword && (
        <BringVault
          onClose={() => setAsksPassword(false)}
          work={async (password) => setArrived(await library.bringProject(t.bring, t.originals, password))}
        />
      )}
      {restoring && (
        <Dialog
          open
          onClose={() => setRestoring(null)}
          title={fill(t.restoreTitle, { date: words.exact(restoring.at) })}
          actions={
            <>
              <Button onClick={() => setRestoring(null)}>{text.common.cancel}</Button>
              <Button
                variant="danger"
                busy={busy === "restore"}
                onClick={async () => {
                  const done = await does(
                    "restore",
                    async () => (await library.restoreFromBackup(restoring.name), true),
                  );
                  if (done) setSaid(t.restored);
                  setRestoring(null);
                }}
              >
                {t.restore}
              </Button>
            </>
          }
        >
          <p>{t.restoreBody}</p>
        </Dialog>
      )}
      <Ready />
    </>
  );
}
