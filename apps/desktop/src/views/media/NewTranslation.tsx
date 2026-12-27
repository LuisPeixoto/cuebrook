import {
  Button,
  Checkbox,
  Dialog,
  fill,
  KeyValues,
  Notice,
  PageHeader,
  Panel,
  PrivacyBadge,
  RadioCards,
  Segmented,
  Select,
  Slider,
  TextField,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { Choices, Glossary, LayerView, ModelsView, Provider, Tone } from "../../lib/library.ts";
import { fileName } from "../../lib/plugins.ts";
import { go, hrefOf } from "../../lib/router.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { usePlugins } from "../../lib/use-plugins.ts";
import { languageCodes, useWords } from "../../lib/words.ts";

/** The ones shown first. The others are in a list. */
const common = ["pt-BR", "pt-PT", "en", "es", "fr", "de", "it", "ru", "zh-Hans", "ar", "ja", "uk"];
const tones = ["natural", "formal", "informal", "technical"] as const;
/** Letters in a second of the smallest translator, on a computer of eight threads. Only for an idea of the time. */
const SPEED = 50;

export function NewTranslation({ media }: { media: string }) {
  const { value, problem } = useRead(
    async (library) => {
      const file = await library.readMedia(media);
      const source = await library.mainLayer(media);
      return {
        file,
        source: source && (await library.readLayer(source)),
        layers: await library.readLayers(media),
        models: await library.readModels(),
        providers: await library.readProviders(),
        glossaries: await library.readGlossaries(),
        choices: await library.readChoices(file.project),
      };
    },
    media,
    "models",
    "library",
  );
  if (!value) return <Reading problem={problem} />;
  if (!value.source) return <NoText media={media} />;
  const letters = value.source.lines.reduce((sum, line) => sum + (line.segment?.text.length ?? 0), 0);
  return (
    <Form
      {...value}
      media={media}
      name={value.file.name}
      project={value.file.project}
      from={value.source.layer.language}
      passages={value.source.lines.length}
      letters={letters}
    />
  );
}

function NoText({ media }: { media: string }) {
  const text = useText();
  const t = text.translation;
  return (
    <>
      <PageHeader title={t.new} />
      <Notice
        tone="info"
        title={t.noText}
        actions={<Button href={hrefOf({ page: "transcribe" }, { media })}>{text.transcribe.title}</Button>}
      >
        {t.noTextBody}
      </Notice>
      <Ready />
    </>
  );
}

function Form(props: {
  media: string;
  name: string;
  project: string;
  from: string;
  passages: number;
  letters: number;
  layers: LayerView[];
  models: ModelsView;
  providers: Provider[];
  glossaries: Glossary[];
  choices: Choices;
}) {
  const { media, from, passages, letters, layers, models, glossaries, choices, project } = props;
  const text = useText();
  const t = text.translate;
  const words = useWords();
  const { library, run } = useDesk();
  const there = new Set(layers.filter((one) => one.kind === "translation").map((one) => one.language));
  const same = (code: string) => code === from || (from === "pt" && code === "pt-BR");
  const [languages, setLanguages] = useState<string[]>(
    (choices.languages ?? ["pt-BR"]).filter((code) => !same(code) && !there.has(code)),
  );
  const providers = props.providers.filter((one) => one.translates && (one.hasKey || one.address));
  const [outside, setOutside] = useState(!!choices.translator?.service);
  const [picker, setPicker] = useState(choices.translator?.service ?? providers[0]?.id ?? "");
  const [picked, setPicked] = useState(choices.translator?.service ? null : (choices.translator?.model ?? null));
  const [tone, setTone] = useState<Tone>(choices.tone ?? "natural");
  const [literal, setLiteral] = useState(choices.literal ?? 2);
  const [name, setName] = useState("");
  const [fall, setFall] = useState(true);
  const [asked, setAsked] = useState(false);
  const [busy, setBusy] = useState(false);

  const local = models.models.filter((model) => model.kind !== "speech" && model.state === "installed");
  const own = models.own.filter((model) => model.file.endsWith(".gguf"));
  const plugins = usePlugins("translation");
  const options = [
    ...local.map((model) => ({
      value: model.id,
      label: model.name,
      hint: fill(t.modelHint, { about: t.about[model.id as keyof typeof t.about] ?? model.licence }),
    })),
    ...own.map((model) => ({ value: model.file, label: fileName(model.file), hint: text.transcribe.own })),
    ...plugins.options,
  ];
  const offer = models.models.find((model) => model.id === models.suggestedTranslator)!;
  const model =
    [picked, models.suggestedTranslator].find((id) => options.some((one) => one.value === id)) ?? options[0]?.value;
  const service = outside ? providers.find((one) => one.id === picker) : undefined;
  const plugin = outside ? undefined : plugins.of(model);
  const serviceName = service
    ? service.name || text.providers.compatible
    : plugins.isAway(plugin)
      ? plugin!.name
      : undefined;
  const count = languages.length;
  const cost =
    service?.textPrice != null ? words.money((letters * count * service.textPrice) / 1e6) : text.transcribe.noPrice;
  const used = glossaries.filter((one) => !one.projects.length || one.projects.includes(project));
  const toggle = (code: string, on: boolean) =>
    setLanguages(on ? [...languages, code] : languages.filter((one) => one !== code));
  const languageList = words.count(count, text.counts.languages);

  const send = async () => {
    setAsked(false);
    setBusy(true);
    const ask = {
      languages,
      model: service ? service.textModel : model!,
      service: service?.id ?? null,
      tone,
      literal,
      // What takes over when a service fails never sends the text to someone else.
      otherwise: service && fall && model && !plugins.isAway(plugins.of(model)) ? model : null,
      name: name.trim(),
    };
    const done = await run(async () => {
      const tasks = await library.translate([media], ask);
      await library.setChoices(project, {
        ...choices,
        languages,
        translator: { model: ask.model, service: ask.service },
        tone,
        literal,
      });
      return tasks;
    });
    setBusy(false);
    if (done) go({ page: "media", media, step: count > 1 ? "languages" : "translation" });
  };
  const more = languageCodes.filter((code) => !common.includes(code) && !same(code) && !languages.includes(code));
  const shown = [...common, ...languages.filter((code) => !common.includes(code))].filter((code) => !same(code));
  return (
    <>
      <PageHeader
        title={text.translation.new}
        description={fill(t.description, {
          name: props.name,
          language: words.language(from),
          passages: words.count(passages, text.counts.passages),
        })}
      />
      <div className="with-side">
        <div className="stack">
          <Panel title={t.languages}>
            <div className="languages" role="group" aria-label={t.languages}>
              {shown.map((code) => (
                <Checkbox
                  key={code}
                  label={words.language(code)}
                  hint={there.has(code) ? t.already : undefined}
                  checked={languages.includes(code)}
                  onChange={(on) => toggle(code, on)}
                />
              ))}
            </div>
            <Select
              label={t.more}
              value=""
              onChange={(event) => event.target.value && toggle(event.target.value, true)}
              options={[
                { value: "", label: t.choose },
                ...more.map((code) => ({ value: code, label: words.language(code) })),
              ]}
            />
            <p className="quiet text-small">{t.portuguese}</p>
          </Panel>
          <Panel title={t.engine} actions={<a href={hrefOf({ page: "models" })}>{text.transcribe.more}</a>}>
            <Segmented
              label={t.where}
              value={outside ? "outside" : "here"}
              onChange={(value) => setOutside(value === "outside")}
              options={[
                { value: "here", label: text.transcribe.here },
                { value: "outside", label: text.transcribe.outside },
              ]}
            />
            {outside ? (
              providers.length ? (
                <>
                  <RadioCards
                    label={text.transcribe.outside}
                    hideLabel
                    columns={2}
                    value={picker}
                    onChange={setPicker}
                    options={providers.map((one) => ({
                      value: one.id,
                      label: one.name || text.providers.compatible,
                      hint: one.textModel || t.ownModel,
                    }))}
                  />
                  {options.length > 0 && (
                    <Checkbox label={t.fall} hint={t.fallHint} checked={fall} onChange={setFall} />
                  )}
                </>
              ) : (
                <Notice
                  tone="info"
                  title={text.transcribe.noKeys}
                  actions={<Button href={hrefOf({ page: "providers" })}>{text.transcribe.addKey}</Button>}
                />
              )
            ) : options.length ? (
              <RadioCards
                label={t.engine}
                hideLabel
                columns={2}
                options={options}
                value={model ?? ""}
                onChange={setPicked}
              />
            ) : (
              <Notice
                tone="info"
                title={t.noModels}
                actions={
                  offer.arriving === null ? (
                    <Button
                      variant="strong"
                      disabled={models.offline}
                      onClick={() => run(() => library.downloadModel(offer.id))}
                    >
                      {fill(text.transcribe.getModel, { name: offer.name })}
                    </Button>
                  ) : (
                    <Button href={hrefOf({ page: "model", model: offer.id })}>
                      {fill(text.transcribe.arriving, { name: offer.name })}
                    </Button>
                  )
                }
              >
                {fill(t.noModelsBody, { name: offer.name, size: words.size(offer.size) })}
              </Notice>
            )}
          </Panel>
          <Panel title={t.manner}>
            <Segmented
              label={t.tone}
              showLabel
              value={tone}
              onChange={(value) => setTone(value as Tone)}
              options={tones.map((value) => ({ value, label: t.tones[value] }))}
            />
            <Slider
              label={t.literal}
              min={0}
              max={4}
              value={literal}
              onChange={setLiteral}
              format={(value) => t.literals[value]}
            />
            <p className="quiet text-small">{t.context}</p>
            <TextField
              label={t.name}
              hint={t.nameHint}
              value={name}
              maxLength={120}
              onChange={(event) => setName(event.target.value)}
            />
          </Panel>
          <Panel title={text.nav.glossaries} actions={<a href={hrefOf({ page: "glossaries" })}>{t.edit}</a>}>
            {used.length ? (
              <KeyValues
                items={used.map((one) => ({
                  label: one.name,
                  value: words.count(one.terms.length, text.counts.terms),
                }))}
              />
            ) : (
              <p className="quiet">{t.noGlossary}</p>
            )}
            <p className="quiet text-small">{t.glossaryHint}</p>
          </Panel>
        </div>
        <Panel title={text.transcribe.summary}>
          <KeyValues
            items={[
              { label: t.translations, value: languageList },
              ...(serviceName
                ? [
                    { label: text.transcribe.sends, value: t.sends },
                    { label: text.transcribe.keeps, value: t.keeps },
                    { label: text.transcribe.estimate, value: cost },
                  ]
                : [
                    { label: t.time, value: words.duration(((letters * count) / SPEED) * 1000) },
                    { label: text.transcribe.cost, value: text.transcribe.noCost },
                  ]),
            ]}
          />
          <PrivacyBadge connected={serviceName && t.leaves} />
          <Button
            variant="primary"
            full
            busy={busy}
            disabled={!count || (outside ? !service : !model)}
            onClick={() => (serviceName ? setAsked(true) : void send())}
          >
            {fill(t.start, { languages: languageList })}
          </Button>
          <p className="quiet text-small">{t.original}</p>
        </Panel>
      </div>
      {asked && serviceName && (
        <Dialog
          open
          onClose={() => setAsked(false)}
          title={fill(text.transcribe.sendTitle, { name: serviceName })}
          actions={
            <>
              <Button onClick={() => setAsked(false)}>{text.common.cancel}</Button>
              <Button variant="primary" onClick={() => void send()}>
                {text.transcribe.send}
              </Button>
            </>
          }
        >
          <p>{fill(t.sendBody, { name: props.name })}</p>
          <KeyValues
            items={[
              { label: text.transcribe.sends, value: t.sends },
              { label: text.transcribe.keeps, value: t.keeps },
              { label: text.transcribe.estimate, value: cost },
            ]}
          />
          {service?.textPrice != null && <p className="quiet text-small">{text.providers.priceDate}</p>}
        </Dialog>
      )}
      <Ready />
    </>
  );
}
