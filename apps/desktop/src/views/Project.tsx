import {
  Button,
  Chip,
  DataTable,
  EmptyState,
  fill,
  KeyValues,
  MenuButton,
  PageHeader,
  Panel,
  Picture,
  Progress,
  RadioCards,
  TextArea,
  Waveform,
  type Column,
  type MenuItem,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { MediaDialog } from "../dialogs/MediaDialog.tsx";
import { RemoveMedia } from "../dialogs/ProjectDialogs.tsx";
import { mediaLine, trackLine, trackName } from "../lib/files.ts";
import { useText } from "../lib/i18n/index.tsx";
import type { Media } from "../lib/library.ts";
import { go, hrefOf } from "../lib/router.ts";
import { useDesk, useLibraryEvent, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

type State = "ready" | "waiting" | "failed" | "pictureOnly" | "missing" | "changed";
/** What matters most comes first: a file that is away says more than one that is ready. */
export function stateOf(media: Media): State {
  if (media.source !== "here") return media.source;
  if (media.preparation === "waiting") return "waiting";
  if (media.preparation === "failed") return "failed";
  return media.chosen ? "ready" : "pictureOnly";
}
const tones = {
  ready: "positive",
  waiting: "info",
  failed: "negative",
  pictureOnly: "neutral",
  missing: "negative",
  changed: "warning",
} as const;

export function Project({ id, query }: { id: string; query: URLSearchParams }) {
  const text = useText();
  const t = text.project;
  const words = useWords();
  const { library, run } = useDesk();
  const { value, problem } = useRead((library) => library.readProject(id), id);
  const [chosen, setChosen] = useState<string | null>(query.get("media"));
  const [dialog, setDialog] = useState<{ what: "trouble" | "remove"; media: Media } | null>(null);
  const [progress, setProgress] = useState<Record<string, number>>({});
  useLibraryEvent((event) => {
    if (event.kind === "preparing") setProgress((all) => ({ ...all, [event.media]: event.done }));
  });
  const tasks = useRead((library) => library.readTasks(), "tasks", "tasks").value;
  if (!value) return <Reading problem={problem} />;

  const { project, media } = value;
  const add = async (folder: boolean) => {
    const title = folder ? text.importing.chooseFolder : text.importing.chooseFiles;
    if (await run(() => library.chooseMedia(folder, true, title))) go({ page: "import", project: id });
  };
  if (!media.length) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{project.name}</h1>
        <EmptyState
          title={t.emptyTitle}
          actions={
            <>
              <Button variant="primary" icon="plus" onClick={() => add(false)}>
                {t.choose}
              </Button>
              <Button icon="folder" onClick={() => add(true)}>
                {text.importing.chooseFolder}
              </Button>
              <Button icon="gear" href={hrefOf({ page: "project-settings", project: id })}>
                {t.settings}
              </Button>
            </>
          }
        >
          {t.emptyBody} {t.originalsHint}
        </EmptyState>
        <Ready />
      </div>
    );
  }

  const selected = media.find((one) => one.id === chosen) ?? media[0];
  /** The last transcription of a media that was not given up. */
  const taskOf = (one: Media) =>
    tasks?.filter((task) => task.media === one.id && task.kind === "transcribe" && task.state !== "cancelled").at(-1);
  const items = (one: Media): MenuItem[] => {
    const state = stateOf(one);
    return [
      ...(taskOf(one) ? [{ id: "transcript", label: t.transcript }] : []),
      ...(taskOf(one)?.state === "done" ? [{ id: "export", label: text.steps.export }] : []),
      ...(taskOf(one)?.state === "done" || !one.chosen ? [{ id: "translate", label: text.translation.translate }] : []),
      ...(one.chosen ? [{ id: "transcribe", label: t.transcribe }] : []),
      ...(state === "missing" || state === "changed" ? [{ id: "find", label: t.find }] : []),
      ...(state === "failed" ? [{ id: "again", label: t.prepareAgain }] : []),
      { id: "remove", label: t.removeMedia, danger: true },
    ];
  };
  const find = async (one: Media) => {
    await run(() => library.findMedia(one.id, fill(t.missingTitle, { name: one.name })));
    setDialog(null);
  };
  const again = async (one: Media) => {
    await run(() => library.prepareAgain(one.id));
    setDialog(null);
  };
  const columns: Column<Media>[] = [
    {
      id: "media",
      label: t.media,
      width: 38,
      render: (one) => (
        <span className="media-name">
          <MediaPicture media={one} />
          <span>
            <strong>{one.name}</strong>
            <small className="quiet">{mediaLine(one, text, words)}</small>
          </span>
        </span>
      ),
    },
    { id: "duration", label: t.duration, width: 14, render: (one) => words.duration(one.probe.duration) },
    {
      id: "text",
      label: t.transcript,
      width: 18,
      render: (one) => {
        const task = taskOf(one);
        return task ? (
          <a href={hrefOf({ page: "task", task: task.id })} onClick={(event) => event.stopPropagation()}>
            {text.task.states[task.state]}
          </a>
        ) : (
          ""
        );
      },
    },
    {
      id: "state",
      label: t.state,
      width: 22,
      render: (one) => {
        const state = stateOf(one);
        const done = progress[one.id];
        const share =
          state === "waiting" && done && one.probe.duration ? Math.min(99, (done / one.probe.duration) * 100) : 0;
        return (
          <Chip tone={tones[state]}>{share ? `${t.states[state]} ${words.number(share)}%` : t.states[state]}</Chip>
        );
      },
    },
    {
      id: "actions",
      label: "",
      width: 8,
      align: "end",
      render: (one) => (
        <MenuButton
          name={one.name}
          items={items(one)}
          onPick={(what) => {
            if (what === "transcript") go({ page: "task", task: taskOf(one)!.id });
            if (what === "export") go({ page: "media", media: one.id, step: "export" });
            if (what === "translate") go({ page: "media", media: one.id, step: "languages" });
            if (what === "transcribe") go({ page: "transcribe" }, { project: id, media: one.id });
            if (what === "find") void find(one);
            if (what === "again") void again(one);
            if (what === "remove") setDialog({ what: "remove", media: one });
          }}
        />
      ),
    },
  ];
  const total = media.reduce((sum, one) => sum + (one.probe.duration ?? 0), 0);
  return (
    <>
      <PageHeader
        title={project.name}
        description={fill(t.summary, {
          media: words.count(media.length, text.counts.media),
          duration: words.duration(total),
        })}
        actions={
          <>
            <Button icon="gear" href={hrefOf({ page: "project-settings", project: id })}>
              {t.settings}
            </Button>
            <Button icon="plus" href={hrefOf({ page: "import", project: id })}>
              {t.addMedia}
            </Button>
            <Button variant="primary" icon="wave" href={hrefOf({ page: "transcribe" }, { project: id })}>
              {t.transcribe}
            </Button>
          </>
        }
      />
      <div className="with-side">
        <div className="table-box">
          <DataTable
            caption={t.media}
            columns={columns}
            rows={media}
            rowKey={(one) => one.id}
            minWidth={760}
            selected={selected.id}
            onSelect={(key) => {
              setChosen(key);
              const one = media.find((item) => item.id === key)!;
              if (["missing", "changed", "failed"].includes(stateOf(one))) setDialog({ what: "trouble", media: one });
            }}
          />
        </div>
        <div className="stack">
          <Sound media={selected} />
          <Progresses media={selected} />
          <Notes project={id} />
          <Panel title={t.originals}>
            <p className="quiet text-small">{t.originalsBody}</p>
            <KeyValues
              items={[
                { label: t.originalsSize, value: words.size(value.originals) },
                { label: t.workingSize, value: words.size(value.working) },
              ]}
            />
          </Panel>
        </div>
      </div>
      {dialog?.what === "trouble" && (
        <MediaDialog
          media={dialog.media}
          onFind={() => find(dialog.media)}
          onAgain={() => again(dialog.media)}
          onClose={() => setDialog(null)}
        />
      )}
      {dialog?.what === "remove" && (
        <RemoveMedia id={dialog.media.id} name={dialog.media.name} onClose={() => setDialog(null)} />
      )}
      <Ready />
    </>
  );
}

/** How much of each language of the selected file was reviewed. */
function Progresses({ media }: { media: Media }) {
  const t = useText();
  const words = useWords();
  const layers = useRead(
    (library) => library.readLayers(media.id),
    `layers ${media.id}`,
    "library",
    "text",
    "tasks",
  ).value;
  const shown = layers?.filter((one) => one.chosen && one.kind !== "subtitles" && one.segments > 0) ?? [];
  if (!shown.length) return null;
  return (
    <Panel title={t.languages.progress}>
      {shown.map((one) => (
        <a
          key={one.id}
          className="plain-link"
          href={hrefOf({ page: "media", media: media.id, step: "languages" })}
          aria-label={words.language(one.language)}
        >
          <Progress
            size="sm"
            label={words.language(one.language)}
            value={(one.reviewed * 100) / one.segments}
            detail={`${words.number(Math.floor((one.reviewed * 100) / one.segments))}%`}
          />
        </a>
      ))}
    </Panel>
  );
}

/** What people write about the project. It is saved when they leave the field. */
function Notes({ project }: { project: string }) {
  const t = useText().project;
  const { library, run } = useDesk();
  const choices = useRead((library) => library.readChoices(project), `choices ${project}`).value;
  const [draft, setDraft] = useState<string>();
  if (!choices) return null;
  const notes = draft ?? choices.notes ?? "";
  return (
    <Panel title={t.notes}>
      <TextArea
        label={t.notes}
        hideLabel
        hint={t.notesHint}
        rows={4}
        maxLength={8000}
        value={notes}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={() =>
          draft !== undefined &&
          run(async () => library.setChoices(project, { ...(await library.readChoices(project)), notes: draft }))
        }
      />
    </Panel>
  );
}

function MediaPicture({ media }: { media: Media }) {
  const src = useRead(
    async (library) => (media.probe.video ? library.readPicture(media.id) : null),
    `${media.id} ${media.preparation}`,
  ).value;
  return <Picture src={src} icon={media.probe.video ? "film" : "wave"} />;
}

/** The sound of the selected media: its waveform, and the choice of track when there is more than one. */
function Sound({ media }: { media: Media }) {
  const text = useText();
  const t = text.project;
  const words = useWords();
  const { library, run } = useDesk();
  const duration = media.probe.duration ?? 0;
  const wave = useRead(
    (library) => library.readWaveform(media.id, 0, duration, 160),
    `${media.id} ${media.preparation} ${media.chosen}`,
  ).value;
  return (
    <Panel title={media.name}>
      {wave?.length ? (
        <Waveform
          label={fill(t.waveform, { name: media.name })}
          peaks={wave.map(([low, high]) => Math.max(-low, high) / 127)}
          duration={duration / 1000}
        />
      ) : (
        <p className="quiet text-small">{media.chosen ? t.noWaveform : t.noSound}</p>
      )}
      {media.tracks.length > 1 && (
        <RadioCards
          label={t.track}
          value={media.chosen ?? ""}
          onChange={(track) => void run(() => library.chooseTrack(media.id, track))}
          options={media.tracks.map((track, index) => ({
            value: track.id,
            label: trackName(track, index, text),
            hint: trackLine(track, text, words),
          }))}
        />
      )}
    </Panel>
  );
}
