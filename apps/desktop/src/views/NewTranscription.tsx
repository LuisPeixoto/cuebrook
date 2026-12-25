import {
  Button,
  Checkbox,
  DataTable,
  fill,
  KeyValues,
  Notice,
  PageHeader,
  Panel,
  PrivacyBadge,
  Progress,
  RadioCards,
  Select,
  Slider,
  TextField,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { LowMemory } from "../dialogs/ModelDialogs.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { LibraryView, Media, ModelsView } from "../lib/library.ts";
import { go, hrefOf } from "../lib/router.ts";
import type { Settings } from "../lib/settings.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { languageCodes, useWords } from "../lib/words.ts";

export function NewTranscription({ query, settings }: { query: URLSearchParams; settings: Settings }) {
  const [asked, setProject] = useState(query.get("project"));
  const library = useRead((library) => library.read(), "library");
  const ready = library.value?.projects.filter((one) => one.shelf.shelf === "active" && one.media > 0) ?? [];
  // With a single project there is nothing to choose.
  const project = asked ?? (ready.length === 1 ? ready[0].id : "");
  const models = useRead((library) => library.readModels(), "models", "models");
  const media = useRead(
    async (library) => (project ? (await library.readProject(project)).media : []),
    `media ${project}`,
  );
  if (!library.value || !models.value) return <Reading problem={library.problem ?? models.problem} />;
  return (
    <Form
      view={library.value}
      models={models.value}
      media={media.value ?? []}
      only={query.get("media")}
      preferred={settings.model}
      project={project}
      onProject={setProject}
    />
  );
}

/** Whisper writes a language with two or three letters, and does not tell the variants of a country apart. */
const spoken = [...new Set(languageCodes.map((code) => code.split("-")[0]))];

function Form(props: {
  view: LibraryView;
  models: ModelsView;
  media: Media[];
  only: string | null;
  preferred?: string;
  project: string;
  onProject: (id: string) => void;
}) {
  const text = useText();
  const t = text.transcribe;
  const words = useWords();
  const { library, run, live } = useDesk();
  const { models: all, own, hardware, suggested } = props.models;
  const [off, setOff] = useState<ReadonlySet<string>>(new Set());
  const [picked, setPicked] = useState<string | null>(null);
  const [language, setLanguage] = useState("");
  const [beam, setBeam] = useState(5);
  const [prompt, setPrompt] = useState("");
  const [warned, setWarned] = useState(false);
  const [busy, setBusy] = useState(false);

  // From a file of a project comes only that file; from the project come all of them.
  const heard = props.media.filter((media) => media.chosen);
  const isOn = (media: Media) =>
    off.has(media.id) ? false : !props.only || media.id === props.only || off.has(`+${media.id}`);
  const toggle = (media: Media, on: boolean) => {
    const next = new Set(off);
    next.delete(media.id);
    next.delete(`+${media.id}`);
    next.add(on ? `+${media.id}` : media.id);
    setOff(next);
  };
  const chosen = heard.filter(isOn);
  const duration = chosen.reduce((sum, media) => sum + (media.probe.duration ?? 0), 0);

  const installed = all.filter((model) => model.state === "installed");
  const options = [
    ...installed.map((model) => ({
      value: model.id,
      label: model.name,
      hint: fill(t.engineHint, { level: text.models.levels[model.accuracy - 1], memory: words.size(model.memory) }),
    })),
    ...own.map((model) => ({ value: model.file, label: model.file, hint: t.own })),
  ];
  const wanted = [picked, props.preferred, suggested].find((id) => options.some((option) => option.value === id));
  const modelId = wanted ?? options[0]?.value;
  const model = installed.find((one) => one.id === modelId);
  const smaller = [...installed].reverse().find((one) => one.memory <= hardware.freeMemory && one.id !== modelId);
  const offer = all.find((one) => one.id === suggested)!;
  const arriving = live.models[offer.id] ?? offer.arriving;

  const send = async (id: string) => {
    setWarned(false);
    setBusy(true);
    const asked = { model: id, language: language || null, prompt: prompt.trim(), beam };
    const tasks = await run(() =>
      library.transcribe(
        chosen.map((media) => media.id),
        asked,
      ),
    );
    setBusy(false);
    if (tasks) go(tasks.length === 1 ? { page: "task", task: tasks[0] } : { page: "tasks" });
  };
  const start = () => {
    if (model && model.memory > hardware.freeMemory) setWarned(true);
    else if (modelId) void send(modelId);
  };
  const files = words.count(chosen.length, text.counts.files);
  return (
    <>
      <PageHeader
        title={t.title}
        description={chosen.length ? fill(t.description, { files, duration: words.duration(duration) }) : t.nothing}
      />
      <div className="with-side">
        <div className="stack">
          <Panel
            title={t.files}
            actions={
              <Button icon="plus" href={hrefOf({ page: "import", project: props.project || undefined })}>
                {text.project.addMedia}
              </Button>
            }
          >
            <Select
              label={t.project}
              value={props.project}
              onChange={(event) => props.onProject(event.target.value)}
              options={[
                { value: "", label: t.noProject },
                ...props.view.projects
                  .filter((project) => project.shelf.shelf === "active" && project.media > 0)
                  .map((project) => ({ value: project.id, label: project.name })),
              ]}
            />
            {heard.length > 0 && (
              <DataTable
                caption={t.files}
                rows={heard}
                rowKey={(media) => media.id}
                columns={[
                  {
                    id: "file",
                    label: t.file,
                    width: 72,
                    render: (media) => (
                      <Checkbox label={media.name} checked={isOn(media)} onChange={(on) => toggle(media, on)} />
                    ),
                  },
                  {
                    id: "duration",
                    label: t.duration,
                    width: 28,
                    render: (media) => words.duration(media.probe.duration),
                  },
                ]}
              />
            )}
          </Panel>
          <Panel title={t.engine} actions={<a href={hrefOf({ page: "models" })}>{t.more}</a>}>
            {options.length ? (
              <RadioCards
                label={t.engine}
                hideLabel
                columns={2}
                options={options}
                value={modelId ?? ""}
                onChange={setPicked}
              />
            ) : arriving !== null && offer.arriving !== null ? (
              <Progress label={fill(t.arriving, { name: offer.name })} value={((arriving ?? 0) / offer.size) * 100} />
            ) : (
              <Notice
                tone="info"
                title={t.noModels}
                actions={
                  <Button variant="strong" onClick={() => run(() => library.downloadModel(offer.id))}>
                    {fill(t.getModel, { name: offer.name })}
                  </Button>
                }
              >
                {fill(t.noModelsBody, { name: offer.name, size: words.size(offer.size) })}
              </Notice>
            )}
          </Panel>
          <Panel title={t.language}>
            <Select
              label={t.spoken}
              hint={t.detectHint}
              value={language}
              onChange={(event) => setLanguage(event.target.value)}
              options={[
                { value: "", label: t.detect },
                ...spoken.map((code) => ({ value: code, label: words.language(code) })),
              ]}
            />
          </Panel>
          <Panel title={t.advanced}>
            <Slider label={t.beam} value={beam} min={1} max={8} step={1} onChange={setBeam} />
            <p className="quiet text-small">{t.beamHint}</p>
            <TextField
              label={t.prompt}
              hint={t.promptHint}
              value={prompt}
              maxLength={600}
              onChange={(event) => setPrompt(event.target.value)}
            />
            <p className="quiet text-small">{t.speech}</p>
          </Panel>
        </div>
        <Panel title={t.summary}>
          <KeyValues
            items={[
              { label: t.total, value: words.duration(duration) },
              ...(model
                ? [
                    {
                      label: t.needed,
                      value: fill(t.neededOf, {
                        memory: words.size(model.memory),
                        free: words.size(hardware.freeMemory),
                      }),
                    },
                  ]
                : []),
              { label: t.cost, value: t.noCost },
            ]}
          />
          <PrivacyBadge />
          <Button variant="primary" full busy={busy} disabled={!chosen.length || !modelId} onClick={start}>
            {fill(t.start, { files })}
          </Button>
          <p className="quiet text-small">{t.preparing}</p>
        </Panel>
      </div>
      {warned && model && (
        <LowMemory
          model={model}
          free={hardware.freeMemory}
          smaller={smaller}
          onSmaller={() => void send(smaller!.id)}
          onAnyway={() => void send(model.id)}
          onClose={() => setWarned(false)}
        />
      )}
      <Ready />
    </>
  );
}
