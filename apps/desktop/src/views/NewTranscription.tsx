import {
  Button,
  Checkbox,
  DataTable,
  Dialog,
  KeyValues,
  Notice,
  PageHeader,
  Panel,
  PrivacyBadge,
  Progress,
  RadioCards,
  Segmented,
  Select,
  Slider,
  TextField,
  fill,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { LowMemory } from "../dialogs/ModelDialogs.tsx";
import { useSettings } from "../lib/desk-settings.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { LibraryView, Media, ModelsView, Provider } from "../lib/library.ts";
import { go, hrefOf } from "../lib/router.ts";
import { fileName } from "../lib/plugins.ts";
import type { Settings } from "../lib/settings.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { usePlugins } from "../lib/use-plugins.ts";
import { languageCodes, useWords } from "../lib/words.ts";
import { VoicesModel } from "./VoicesModel.tsx";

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
  const providers = useRead((library) => library.readProviders(), "providers");
  if (!library.value || !models.value || !providers.value)
    return <Reading problem={library.problem ?? models.problem} />;
  return (
    <Form
      view={library.value}
      models={models.value}
      providers={providers.value.filter((one) => one.transcribes && (one.hasKey || one.address))}
      media={media.value ?? []}
      only={query.get("media")}
      preferred={query.get("model") ?? settings.model}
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
  providers: Provider[];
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
  // What the project always expects is there from the start, and can be changed for this time.
  const expected = useRead((library) => library.readChoices(props.project), `choices ${props.project}`).value?.expected;
  const [typed, setPrompt] = useState<string | null>(null);
  const prompt = typed ?? expected ?? "";
  const [warned, setWarned] = useState(false);
  const [outside, setOutside] = useState(false);
  const [asked, setAsked] = useState(false);
  const [picker, setPicker] = useState(props.providers[0]?.id ?? "");
  const [then, setThen] = useState<string[]>([]);
  const [captions, setCaptions] = useState(false);
  const [voices, setVoices] = useState(false);
  const [many, setMany] = useState(false);
  const [tongues, setTongues] = useState<string[]>([]);
  const [people, setPeople] = useState("");
  const { settings } = useSettings();
  const looks = useRead((library) => library.readStyles(), "styles", "library").value;
  const styles = looks && [...looks.ready, ...looks.own];
  const ears = all.some((one) => one.kind === "voices" && one.state === "installed");
  const translator = all.find((one) => one.id === props.models.suggestedTranslator);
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

  const installed = all.filter((model) => model.kind === "speech" && model.state === "installed");
  const plugins = usePlugins("transcription");
  const options = [
    ...installed.map((model) => ({
      value: model.id,
      label: model.name,
      hint: fill(t.engineHint, { level: text.models.levels[model.accuracy - 1], memory: words.size(model.memory) }),
    })),
    ...own
      .filter((model) => model.file.endsWith(".bin"))
      .map((model) => ({ value: model.file, label: fileName(model.file), hint: t.own })),
    ...plugins.options,
  ];
  const wanted = [picked, props.preferred, suggested].find((id) => options.some((option) => option.value === id));
  const modelId = wanted ?? options[0]?.value;
  const model = installed.find((one) => one.id === modelId);
  const smaller = [...installed].reverse().find((one) => one.memory <= hardware.freeMemory && one.id !== modelId);
  const offer = all.find((one) => one.id === suggested)!;
  const arriving = live.models[offer.id] ?? offer.arriving;

  const service = outside ? props.providers.find((one) => one.id === picker) : undefined;
  const plugin = outside ? undefined : plugins.of(modelId);
  const away = plugins.isAway(plugin);
  const serviceName = service ? service.name || text.providers.compatible : away ? plugin!.name : undefined;
  const needsLanguage = !!service && !service.findsLanguage && !language;
  const cost = service?.price ? words.money((duration / 60_000) * service.price) : t.noPrice;

  const send = async (id: string) => {
    setWarned(false);
    setAsked(false);
    setBusy(true);
    const options = {
      model: service ? service.model : id,
      service: service?.id ?? null,
      language: language || null,
      prompt: prompt.trim(),
      beam,
      captions: captions ? (styles?.find((one) => one.id === settings.captionStyle) ?? styles?.[0])?.style : null,
      many: many && !service ? tongues : null,
      voices:
        voices && ears
          ? { people: people ? Number(people) : null, name: text.speakers.unnamed, roles: true, remember: false }
          : null,
    };
    const tasks = await run(async () => {
      const ids = await library.transcribe(
        chosen.map((media) => media.id),
        options,
      );
      for (const id of then.length && translator ? ids : []) {
        await library.translateAfter(id, {
          languages: then,
          model: translator!.id,
          service: null,
          tone: "natural",
          literal: 2,
          otherwise: null,
          name: "",
        });
      }
      return ids;
    });
    setBusy(false);
    if (tasks) go(tasks.length === 1 ? { page: "task", task: tasks[0] } : { page: "tasks" });
  };
  const start = () => {
    if (service || away) setAsked(true);
    else if (model && model.memory > hardware.freeMemory) setWarned(true);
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
            <Segmented
              label={t.where}
              value={outside ? "outside" : "here"}
              onChange={(value) => setOutside(value === "outside")}
              options={[
                { value: "here", label: t.here },
                { value: "outside", label: t.outside },
              ]}
            />
            {outside ? (
              props.providers.length ? (
                <RadioCards
                  label={t.outside}
                  hideLabel
                  columns={2}
                  value={picker}
                  onChange={setPicker}
                  options={props.providers.map((one) => ({
                    value: one.id,
                    label: one.name || text.providers.compatible,
                    hint: one.model,
                  }))}
                />
              ) : (
                <Notice
                  tone="info"
                  title={t.noKeys}
                  actions={<Button href={hrefOf({ page: "providers" })}>{t.addKey}</Button>}
                />
              )
            ) : options.length ? (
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
              value={many && !outside ? "" : language}
              disabled={many && !outside}
              onChange={(event) => setLanguage(event.target.value)}
              options={[
                { value: "", label: t.detect },
                ...spoken.map((code) => ({ value: code, label: words.language(code) })),
              ]}
            />
            <Checkbox
              label={t.many}
              hint={outside ? t.manyOutside : t.manyHint}
              checked={many && !outside}
              disabled={outside}
              onChange={setMany}
            />
            {many && !outside && (
              <div className="languages" role="group" aria-label={t.manyWhich}>
                {["pt", "en", "es", "fr", "de", "it", "ru", "uk", "ar", "zh"].map((code) => (
                  <Checkbox
                    key={code}
                    label={words.language(code)}
                    checked={tongues.includes(code)}
                    onChange={(on) => setTongues(on ? [...tongues, code] : tongues.filter((one) => one !== code))}
                  />
                ))}
              </div>
            )}
            <Checkbox label={t.voices} hint={t.voicesHint} checked={voices} onChange={setVoices} />
            {voices && !ears && <VoicesModel />}
            {voices && ears && (
              <Select
                label={text.speakers.count}
                value={people}
                onChange={(event) => setPeople(event.target.value)}
                options={[
                  { value: "", label: text.speakers.unknown },
                  ...Array.from({ length: 9 }, (_, at) => ({
                    value: String(at + 2),
                    label: fill(text.speakers.exactly, { count: at + 2 }),
                  })),
                ]}
              />
            )}
          </Panel>
          <Panel title={t.then}>
            <Checkbox label={text.steps.captions} hint={t.captionsHint} checked={captions} onChange={setCaptions} />
            {translator?.state === "installed" ? (
              <>
                <div className="languages" role="group" aria-label={t.then}>
                  {["pt-BR", "en", "es", "fr", "de", "it"]
                    .filter((code) => code.split("-")[0] !== language)
                    .map((code) => (
                      <Checkbox
                        key={code}
                        label={words.language(code)}
                        checked={then.includes(code)}
                        onChange={(on) => setThen(on ? [...then, code] : then.filter((one) => one !== code))}
                      />
                    ))}
                </div>
                <p className="quiet text-small">{fill(t.thenHint, { name: translator.name })}</p>
              </>
            ) : (
              <p className="quiet">{t.thenMissing}</p>
            )}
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
              ...(model && !service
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
              ...(serviceName
                ? [
                    { label: t.sends, value: fill(t.sendsAudio, { duration: words.duration(duration) }) },
                    { label: t.keeps, value: t.keepsWhat },
                    { label: t.estimate, value: cost },
                  ]
                : [{ label: t.cost, value: t.noCost }]),
            ]}
          />
          <PrivacyBadge connected={serviceName && t.leaves} />
          {needsLanguage && <Notice tone="warning" title={fill(t.needsLanguage, { name: serviceName! })} />}
          <Button
            variant="primary"
            full
            busy={busy}
            disabled={!chosen.length || needsLanguage || (outside ? !service : !modelId)}
            onClick={start}
          >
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
      {asked && serviceName && (
        <Dialog
          open
          onClose={() => setAsked(false)}
          title={fill(t.sendTitle, { name: serviceName })}
          actions={
            <>
              <Button onClick={() => setAsked(false)}>{text.common.cancel}</Button>
              <Button variant="primary" busy={busy} onClick={() => void send(service ? "" : modelId!)}>
                {t.send}
              </Button>
            </>
          }
        >
          <p>{fill(t.sendBody, { files })}</p>
          <KeyValues
            items={[
              { label: t.sends, value: fill(t.sendsAudio, { duration: words.duration(duration) }) },
              { label: t.keeps, value: t.keepsWhat },
              { label: t.estimate, value: cost },
            ]}
          />
          {service?.price != null && <p className="quiet text-small">{text.providers.priceDate}</p>}
        </Dialog>
      )}
      <Ready />
    </>
  );
}
