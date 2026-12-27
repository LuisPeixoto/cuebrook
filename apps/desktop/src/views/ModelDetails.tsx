import { Button, Chip, DataTable, fill, KeyValues, Notice, PageHeader, Panel, Progress } from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready, sentenceOf } from "../App.tsx";
import { RemoveModel } from "../dialogs/ModelDialogs.tsx";
import { useText } from "../lib/i18n/index.tsx";
import { hrefOf } from "../lib/router.ts";
import type { Settings } from "../lib/settings.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

/** The most spoken, by name. The rest are a number. */
const shown = ["pt", "en", "es", "fr", "de", "it", "ru", "uk", "ar", "zh", "ja", "hi"];
const LANGUAGES = 99;
/** They allow commercial use without asking. For any other, the page tells the user to look. */
export const free = ["MIT", "Apache-2.0"];

export function ModelDetails(props: { id: string; settings: Settings; onChange: (part: Partial<Settings>) => void }) {
  const { id, settings, onChange } = props;
  const text = useText();
  const t = text.model;
  const words = useWords();
  const { library, run, live } = useDesk();
  const { value, problem } = useRead((library) => library.readModels(), "models", "models");
  const acceleration = useRead((library) => library.readAcceleration(), "acceleration", "tasks").value;
  const [removing, setRemoving] = useState(false);
  const [good, setGood] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  if (!value || !acceleration) return <Reading problem={problem} />;
  const model = value.models.find((one) => one.id === id);
  if (!model) {
    return (
      <>
        <PageHeader title={text.nav.models} />
        <Notice
          tone="warning"
          title={t.missing}
          actions={<Button href={hrefOf({ page: "models" })}>{text.nav.models}</Button>}
        />
        <Ready />
      </>
    );
  }
  const installed = model.state === "installed";
  const isDefault = (settings.model ?? value.suggested) === id;
  const proof = acceleration.proofs.find((one) => one.model === id && one.device === acceleration.device?.name);
  const faster = !!proof?.right && !proof.fell && proof.card !== null && proof.card < proof.processor;
  const card = !acceleration.device
    ? { label: t.works.none, tone: "neutral" }
    : !acceleration.allowed
      ? { label: t.works.off, tone: "neutral" }
      : !proof
        ? { label: t.works.untried, tone: "neutral" }
        : faster
          ? { label: t.works.using, tone: "positive" }
          : proof.fell
            ? { label: text.performance.results.fell, tone: "warning" }
            : proof.right
              ? { label: text.performance.results.slow, tone: "neutral" }
              : { label: text.performance.results.wrong, tone: "warning" };
  const usesCard = faster && acceleration.allowed;
  const places = [
    { where: text.performance.card, what: acceleration.device?.name ?? t.noCard, ...card },
    {
      where: t.processor,
      what: t.anywhere,
      label: usesCard ? t.works.reserve : t.works.ready,
      tone: usesCard ? "info" : "positive",
    },
  ];
  const languages = model.languages ?? shown;
  const verify = async () => {
    setBusy(true);
    setGood((await run(() => library.verifyModel(id))) ?? null);
    setBusy(false);
  };
  return (
    <>
      <PageHeader
        title={model.name}
        description={
          isDefault
            ? t.default
            : model.kind === "speech"
              ? text.models.levels[model.accuracy - 1]
              : text.models.kinds[model.kind]
        }
        actions={
          installed ? (
            <>
              <Button variant="danger" icon="trash" onClick={() => setRemoving(true)}>
                {text.models.remove}
              </Button>
              {!isDefault && model.kind === "speech" && (
                <Button onClick={() => onChange({ model: id })}>{text.models.use}</Button>
              )}
              {model.kind === "speech" && (
                <Button variant="primary" href={hrefOf({ page: "transcribe" }, { model: id })}>
                  {t.transcribe}
                </Button>
              )}
            </>
          ) : (
            model.state !== "changed" &&
            model.arriving === null && (
              <Button variant="primary" disabled={value.offline} onClick={() => run(() => library.downloadModel(id))}>
                {model.state === "partial" ? text.models.resume : text.models.download}
              </Button>
            )
          )
        }
      />
      {model.problem && (
        <Notice tone="negative" title={text.task.states.failed}>
          {sentenceOf(model.problem, text.failures)}
        </Notice>
      )}
      {model.arriving !== null && (
        <Panel>
          <Progress
            label={model.name}
            value={((live.models[id] ?? model.arriving) / model.size) * 100}
            hint={text.models.connected}
          />
        </Panel>
      )}
      <div className="with-side">
        <div className="stack">
          <Panel title={t.what}>
            <p>{model.languages ? t.english : fill(t.all, { count: LANGUAGES })}</p>
            <KeyValues
              items={[
                { label: t.disk, value: words.size(model.size) },
                { label: t.memory, value: words.size(model.memory) },
                { label: t.wordTimes, value: t.yes },
              ]}
            />
          </Panel>
          <Panel title={t.where}>
            <DataTable
              caption={t.where}
              rows={places}
              rowKey={(place) => place.where}
              columns={[
                { id: "engine", label: t.engine, width: 28, render: (place) => place.where },
                { id: "what", label: "", width: 44, render: (place) => place.what },
                {
                  id: "here",
                  label: t.here,
                  width: 28,
                  render: (place) => <Chip tone={place.tone as "neutral"}>{place.label}</Chip>,
                },
              ]}
            />
          </Panel>
          <Panel title={text.models.languages}>
            <div className="cb-row">
              {languages.map((code) => (
                <Chip key={code}>{words.language(code)}</Chip>
              ))}
              {!model.languages && <Chip>{fill(t.more, { count: LANGUAGES - shown.length })}</Chip>}
            </div>
          </Panel>
        </div>
        <div className="stack">
          <Panel title={t.licence}>
            <Chip tone={free.includes(model.licence) ? "positive" : "warning"}>
              {fill(free.includes(model.licence) ? t.commercial : t.checkLicence, { licence: model.licence })}
            </Chip>
            {model.kind === "speaking" && <p className="text-small">{text.dubbing.licence}</p>}
          </Panel>
          <Panel title={t.version}>
            <KeyValues
              items={[
                { label: t.version, value: model.version },
                { label: t.source, value: <span className="address">{new URL(model.url).host}</span> },
              ]}
            />
          </Panel>
          <Panel title={t.integrity}>
            <p className="quiet text-small">{t.integrityBody}</p>
            <p role="status">
              {(good !== null || model.state === "changed") &&
                fill(good && installed ? text.models.good : text.models.bad, { name: model.name })}
            </p>
            {installed && (
              <div>
                <Button busy={busy} onClick={() => void verify()}>
                  {text.models.verify}
                </Button>
              </div>
            )}
          </Panel>
        </div>
      </div>
      {removing && <RemoveModel model={model} onClose={() => setRemoving(false)} />}
      <Ready />
    </>
  );
}
