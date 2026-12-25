import {
  Button,
  Checkbox,
  Chip,
  DataTable,
  DropZone,
  fill,
  KeyValues,
  PageHeader,
  Panel,
  Progress,
  RadioCards,
  Select,
  TextField,
  type Column,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready, sentenceOf } from "../App.tsx";
import { formatLine, formatName, soundLine, trackLine, trackName } from "../lib/files.ts";
import { useText, type Messages } from "../lib/i18n/index.tsx";
import type { ImportFile, ImportView, LibraryView } from "../lib/library.ts";
import { go } from "../lib/router.ts";
import { useDesk, useLibraryEvent, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

const audio = ["MP3", "WAV", "FLAC", "AAC", "M4A", "OGG", "OPUS", "WMA", "AIFF"];
const video = ["MP4", "MKV", "MOV", "AVI", "WebM", "MPEG", "M4V", "TS"];
const tones = {
  ready: "positive",
  "choose-track": "warning",
  "picture-only": "neutral",
  damaged: "negative",
  protected: "negative",
} as const;
const canEnter = (file: ImportFile) =>
  !!file.found && file.found.check !== "damaged" && file.found.check !== "protected";
/** The light copy of the sound: about half of 16 kHz and 16 bits, and the peaks. */
const EXTRA_PER_SECOND = 20_000;

export function Import({ project }: { project?: string }) {
  const { value, problem } = useRead(async (library) => library.read(), "library");
  const table = useRead((library) => library.readImport(), "import", "import");
  if (!value || !table.value) return <Reading problem={problem ?? table.problem} />;
  return <Table view={value} table={table.value} project={project} />;
}

function Table({ view, table, project }: { view: LibraryView; table: ImportView; project?: string }) {
  const text = useText();
  const t = text.importing;
  const words = useWords();
  const { library, run } = useDesk();
  const [off, setOff] = useState<ReadonlySet<string>>(new Set());
  const [streams, setStreams] = useState<Record<string, number>>({});
  const [asked, setAsked] = useState<string | null>(null);
  const [subfolders, setSubfolders] = useState(true);
  const [target, setTarget] = useState(project ?? "");
  const [name, setName] = useState<string | null>(null);
  const [over, setOver] = useState(false);
  const [busy, setBusy] = useState(false);
  useLibraryEvent((event) => {
    if (event.kind === "over") setOver(event.over);
    if (event.kind === "drop") setOver(false);
  });

  const files = table.files.map((file, index) => ({ ...file, index, key: `${index} ${file.folder} ${file.name}` }));
  type Row = (typeof files)[number];
  const isOn = (file: Row) => canEnter(file) && !off.has(file.key);
  const chosen = files.filter(isOn);
  const examined = files.filter((file) => file.found || file.problem).length;
  const active = view.projects.filter((one) => one.shelf.shelf === "active");
  const current = active.find((one) => one.id === target);
  // A name to start from, that the user can change: the folder, or the first file.
  const suggested = table.folder ?? files[0]?.name.replace(/\.[^.]+$/, "") ?? "";
  const newName = name ?? suggested;
  const withTracks = files.filter((file) => isOn(file) && file.found!.probe.audio.length > 1);
  const tracksOf = withTracks.find((file) => file.key === asked) ?? withTracks[0];
  const seconds = chosen.reduce((sum, file) => sum + (file.found!.probe.duration ?? 0) / 1000, 0);
  const heard = chosen.filter((file) => file.found!.probe.audio.length);
  const extra = heard.reduce((sum, file) => sum + ((file.found!.probe.duration ?? 0) / 1000) * EXTRA_PER_SECOND, 0);

  const choose = (folder: boolean) =>
    run(() => library.chooseMedia(folder, subfolders, folder ? t.chooseFolder : t.chooseFiles));
  const accept = async () => {
    setBusy(true);
    const picks = chosen.map((file) => ({ file: file.index, stream: streams[file.key] ?? null }));
    const id = await run(async () => {
      const into = current?.id ?? (await library.createProject(newName.trim(), null));
      // From here on the project exists: trying again after a failure goes to it, and does not make another.
      setTarget(into);
      await library.acceptImport(into, picks);
      return into;
    });
    setBusy(false);
    if (id) go({ page: "project", project: id });
  };

  const columns: Column<Row>[] = [
    {
      id: "file",
      label: t.file,
      width: 31,
      render: (file) => (
        <Checkbox
          label={file.name}
          checked={isOn(file)}
          disabled={!canEnter(file)}
          onChange={(on) => {
            const next = new Set(off);
            if (on) next.delete(file.key);
            else next.add(file.key);
            setOff(next);
          }}
        />
      ),
    },
    {
      id: "format",
      label: t.format,
      width: 18,
      render: ({ format, found }) => {
        if (!found) return formatName(format);
        return found.check === "damaged" ? t.unreadable : formatLine(format, found.probe, found.size, text, words);
      },
    },
    {
      id: "duration",
      label: t.duration,
      width: 16,
      render: ({ found }) => (found ? words.duration(found.probe.duration) : ""),
    },
    {
      id: "audio",
      label: t.audio,
      width: 18,
      render: ({ found }) => {
        if (!found) return "";
        if (found.check === "protected") return t.lockedAudio;
        return found.check === "damaged" ? t.unknownAudio : soundLine(found.probe, text, words);
      },
    },
    {
      id: "check",
      label: t.check,
      width: 17,
      render: (file) => {
        if (file.problem) return <Chip tone="negative">{t.notOpened}</Chip>;
        if (!file.found) return <Chip>{t.waiting}</Chip>;
        const { check } = file.found;
        if (check !== "choose-track") return <Chip tone={tones[check]}>{t.checks[check]}</Chip>;
        return (
          <button type="button" className="chip-button" onClick={() => setAsked(file.key)}>
            <Chip tone={streams[file.key] === undefined ? "warning" : "positive"}>
              {streams[file.key] === undefined ? t.checks[check] : t.checks.ready}
            </Chip>
          </button>
        );
      },
    },
  ];
  const count = words.count(files.length, text.counts.files);
  const notes = notesOf(table, files, text, words.count);
  return (
    <>
      <PageHeader
        title={t.title}
        description={current ? fill(t.into, { name: current.name }) : t.nowhere}
        actions={
          <>
            <Button icon="folder" onClick={() => choose(true)}>
              {t.chooseFolder}
            </Button>
            <Button variant="strong" icon="plus" onClick={() => choose(false)}>
              {t.chooseFiles}
            </Button>
          </>
        }
      />
      <div className="with-side">
        <div className="stack">
          <DropZone title={t.drop} hint={t.dropHint} onPick={() => choose(false)} over={over} />
          {(files.length > 0 || table.busy || notes.length > 0) && (
            <Panel
              title={
                table.folder ? fill(t.foundIn, { files: count, folder: table.folder }) : fill(t.found, { files: count })
              }
            >
              {table.busy && (
                <Progress
                  label={files.length ? fill(t.examining, { done: examined, total: files.length }) : t.looking}
                  value={files.length ? (examined / files.length) * 100 : 0}
                />
              )}
              {files.length > 0 && (
                <DataTable caption={t.file} columns={columns} rows={files} rowKey={(file) => file.key} minWidth={820} />
              )}
              {notes.map((note) => (
                <p key={note} className="quiet text-small">
                  {note}
                </p>
              ))}
            </Panel>
          )}
          {tracksOf && (
            <Panel title={fill(t.tracksOf, { name: tracksOf.name })}>
              <RadioCards
                label={text.project.track}
                hideLabel
                value={String(streams[tracksOf.key] ?? tracksOf.found!.probe.audio[0].stream)}
                onChange={(stream) => setStreams({ ...streams, [tracksOf.key]: Number(stream) })}
                options={tracksOf.found!.probe.audio.map((track, index) => ({
                  value: String(track.stream),
                  label: trackName(track, index, text),
                  hint: [trackLine(track, text, words), index === 0 && t.suggested].filter(Boolean).join(". "),
                }))}
              />
              <p className="quiet text-small">{t.tracksHint}</p>
            </Panel>
          )}
        </div>
        <div className="stack">
          <Panel title={t.options}>
            <Checkbox label={t.subfolders} hint={t.subfoldersHint} checked={subfolders} onChange={setSubfolders} />
            <p className="quiet text-small">{t.extract}</p>
            {!project && (
              <Select
                label={t.target}
                value={current?.id ?? ""}
                onChange={(event) => setTarget(event.target.value)}
                options={[
                  { value: "", label: t.newProject },
                  ...active.map((one) => ({ value: one.id, label: one.name })),
                ]}
              />
            )}
            {!current && (
              <TextField
                label={t.projectName}
                value={newName}
                maxLength={200}
                onChange={(event) => setName(event.target.value)}
              />
            )}
          </Panel>
          <Panel title={t.formats}>
            <Formats title={t.audioFormats} names={audio} />
            <Formats title={t.videoFormats} names={video} />
          </Panel>
          {files.length > 0 && (
            <Panel title={t.summary}>
              <KeyValues
                items={[
                  { label: t.selected, value: words.count(chosen.length, text.counts.files) },
                  { label: t.total, value: words.duration(seconds * 1000) },
                  { label: t.extra, value: words.size(extra) },
                ]}
              />
              <p className="quiet text-small">{t.stream}</p>
              <Button
                variant="primary"
                full
                busy={busy}
                disabled={!chosen.length || table.busy || (!current && !newName.trim())}
                onClick={accept}
              >
                {fill(t.accept, { files: words.count(chosen.length, text.counts.files) })}
              </Button>
            </Panel>
          )}
        </div>
      </div>
      <Ready />
    </>
  );
}

/** The sentences under the table: what is wrong with each file, and what was left out. */
function notesOf(table: ImportView, files: ImportFile[], text: Messages, count: ReturnType<typeof useWords>["count"]) {
  const t = text.importing;
  const notes: string[] = [];
  for (const { name, found, problem } of files) {
    if (problem) notes.push(`${name}: ${sentenceOf(problem, text.failures)}`);
    if (found?.damage) notes.push(fill(t.damages[found.damage], { name }));
    if (found?.check === "protected") notes.push(fill(t.protectedHint, { name }));
  }
  if (!table.busy && !files.length && (table.ignored || table.folder)) notes.push(t.nothing);
  else if (table.ignored) notes.push(fill(t.ignored, { files: count(table.ignored, text.counts.files) }));
  if (table.unread) notes.push(fill(t.unread, { folders: count(table.unread, text.counts.folders) }));
  if (table.cut) notes.push(fill(t.cut, { files: count(files.length, text.counts.files) }));
  return notes;
}

function Formats({ title, names }: { title: string; names: string[] }) {
  return (
    <div className="formats">
      <h3 className="text-small quiet-title">{title}</h3>
      <div className="chips">
        {names.map((name) => (
          <Chip key={name}>{name}</Chip>
        ))}
      </div>
    </div>
  );
}
