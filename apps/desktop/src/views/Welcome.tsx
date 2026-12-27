import {
  Button,
  fill,
  Icon,
  Loading,
  Logo,
  Notice,
  PageHeader,
  Panel,
  Progress,
  RadioCards,
  Toggle,
} from "@cuebrook/ui";
import { useState, type ReactNode } from "react";
import { Failure, Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Model, ModelsView, Trial } from "../lib/library.ts";
import { go, parseRoute, useAddress } from "../lib/router.ts";
import type { Settings } from "../lib/settings.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useUpdates } from "./Updates.tsx";
import { useWords } from "../lib/words.ts";

type Change = (part: Partial<Settings>) => void;

/** From a new installation to a first transcription. Every step can be skipped, and nothing asks for an account. */
export function Welcome({ settings, onChange }: { settings: Settings; onChange: Change }) {
  const { value, problem } = useRead((library) => library.readModels(), "models", "models");
  const { query } = parseRoute(useAddress());
  const [step, setStep] = useState(Number(query.get("step")) || 1);
  const [picked, setPicked] = useState<string | null>(null);
  if (!value) {
    return (
      <Frame step={step}>
        <Reading problem={problem} />
      </Frame>
    );
  }
  const id = picked ?? settings.model ?? value.suggested;
  const model = value.models.find((one) => one.id === id) ?? value.models[0];
  const leave = () => {
    onChange({ welcomed: "yes" });
    go({ page: "home" });
  };
  return (
    <Frame step={step}>
      <Failure />
      {step === 1 && (
        <Choose
          view={value}
          model={model}
          onPick={setPicked}
          onLater={leave}
          onNext={() => {
            onChange({ model: model.id });
            setStep(2);
          }}
        />
      )}
      {step === 2 && <Privacy model={model} onBack={() => setStep(1)} onNext={() => setStep(3)} />}
      {step === 3 && <Try model={model} onBack={() => setStep(2)} onDone={leave} />}
      <Ready />
    </Frame>
  );
}

function Frame({ step, children }: { step: number; children: ReactNode }) {
  const t = useText().welcome;
  return (
    <div className="cb cb-frame">
      <div className="welcome">
        <aside>
          <div className="welcome-brand">
            <Logo size={96} wordmark={false} on="signal" />
            <strong className="text-display">Cuebrook</strong>
            <p>{t.tagline}</p>
          </div>
          <ol aria-label={t.stepsLabel}>
            {t.steps.map((name, index) => (
              <li key={name} aria-current={index === step ? "step" : undefined} data-done={index < step || undefined}>
                <span aria-hidden="true">{index < step ? <Icon name="check" size={14} /> : index + 1}</span>
                {name}
              </li>
            ))}
          </ol>
        </aside>
        <main>{children}</main>
      </div>
    </div>
  );
}

function Choose(props: {
  view: ModelsView;
  model: Model;
  onPick: (id: string) => void;
  onLater: () => void;
  onNext: () => void;
}) {
  const text = useText();
  const t = text.welcome;
  const words = useWords();
  const { library, run } = useDesk();
  const { models, hardware, suggested, free } = props.view;
  const { model } = props;
  // The suggestion first, then one that is more careful and one that is lighter, among those that fit.
  const wanted = models.find((one) => one.id === suggested)!;
  const fit = models.filter((one) => one.kind === "speech" && one.fits && !one.languages);
  const offers = [
    wanted,
    fit.filter((one) => one.size > wanted.size && one.accuracy >= wanted.accuracy).at(-1),
    fit.filter((one) => one.size < wanted.size && one.accuracy < wanted.accuracy).at(-1),
  ].filter((one, index, all): one is Model => !!one && all.indexOf(one) === index);
  const here = model.state === "installed" || model.arriving !== null;
  const left = model.size - (model.bytes ?? 0);
  const fact = (label: string, value: string, hint: string) => (
    <div className="state">
      <span>{label}</span>
      <strong>{value}</strong>
      <span>{hint}</span>
    </div>
  );
  return (
    <>
      <PageHeader title={t.title} description={t.description} />
      <div className="health">
        {fact(text.models.processor, hardware.processor, fill(t.coresCount, { count: words.number(hardware.cores) }))}
        {fact(
          text.models.memory,
          words.size(hardware.memory),
          fill(t.freeOf, { size: words.size(hardware.freeMemory) }),
        )}
        {fact(t.disk, words.size(free), t.diskHint)}
      </div>
      <RadioCards
        label={text.nav.models}
        hideLabel
        value={model.id}
        onChange={props.onPick}
        options={offers.map((one) => ({
          value: one.id,
          label: fill(t.choice, {
            level: text.models.levels[one.accuracy - 1],
            name: one.name,
            size: words.size(one.size),
          }),
          hint: [one.id === suggested && t.suggested, fill(t.uses, { memory: words.size(one.memory) })]
            .filter(Boolean)
            .join(" "),
        }))}
      />
      <FoundModels onBrought={props.onPick} />
      <footer className="welcome-actions">
        <Button onClick={props.onLater}>{t.later}</Button>
        <Button
          variant="primary"
          onClick={async () => {
            if (here || (await run(async () => (await library.downloadModel(model.id), true)))) props.onNext();
          }}
        >
          {here ? t.next : fill(t.download, { size: words.size(left) })}
        </Button>
      </footer>
    </>
  );
}

/** How the model of this visit is arriving, in every step after it was asked for. */
function Arriving({ model }: { model: Model }) {
  const t = useText().welcome;
  const { live } = useDesk();
  if (model.arriving === null) return null;
  const bytes = live.models[model.id] ?? model.arriving;
  return (
    <Panel>
      <Progress
        label={fill(t.arriving, { name: model.name })}
        value={(bytes / model.size) * 100}
        hint={t.arrivingHint}
      />
    </Panel>
  );
}

/** The models of a full installation, or of another computer. They are copied and checked, and nothing is downloaded. */
export function FoundModels({ onBrought }: { onBrought?: (id: string) => void }) {
  const text = useText();
  const t = text.welcome;
  const words = useWords();
  const { library, run, live } = useDesk();
  const near = useRead((library) => library.findModels(null), "near", "models").value;
  const models = useRead((library) => library.readModels(), "models", "models").value?.models;
  const [chosen, setChosen] = useState<Awaited<ReturnType<typeof library.findModels>>>(null);
  const [busy, setBusy] = useState(false);
  const found = chosen ?? near;
  const bring = async () => {
    setBusy(true);
    const ids = await run(() => library.bringModels());
    const speech = ids?.find((id) => models?.some((one) => one.id === id && one.kind === "speech"));
    if (speech) onBrought?.(speech);
    setChosen(null);
    setBusy(false);
  };
  const [id, bytes] = Object.entries(live.models).at(-1) ?? [];
  const moving = models?.find((one) => one.id === id);
  if (busy && moving)
    return <Progress label={fill(t.copying, { name: moving.name })} value={(bytes! / moving.size) * 100} />;
  if (!found)
    return (
      <div>
        <Button
          icon="folder"
          onClick={async () => setChosen((await run(() => library.findModels(t.chooseFolder))) ?? null)}
        >
          {t.haveFolder}
        </Button>
      </div>
    );
  return (
    <Notice
      tone="info"
      title={t.foundTitle}
      actions={
        <Button variant="strong" busy={busy} onClick={bring}>
          {t.useFound}
        </Button>
      }
    >
      {fill(t.foundBody, {
        models: words.count(found.models.length, text.counts.models),
        folder: found.folder,
        size: words.size(found.size),
      })}
    </Notice>
  );
}

function Privacy({ model, onBack, onNext }: { model: Model; onBack: () => void; onNext: () => void }) {
  const text = useText();
  const t = text.welcome;
  const { library, run } = useDesk();
  const { value: updates, again } = useUpdates();
  return (
    <>
      <PageHeader title={t.privacyTitle} description={t.privacyDescription} />
      <Arriving model={model} />
      <Panel>
        <ul className="promises">
          {t.privacy.map((line) => (
            <li key={line}>
              <Icon name="check" size={18} />
              {line}
            </li>
          ))}
        </ul>
        {updates?.signed && (
          <Toggle
            label={text.updates.daily}
            hint={text.updates.dailyHint}
            checked={updates.plan.look}
            onChange={(look) => void run(() => library.setUpdatePlan({ ...updates.plan, look })).then(again)}
          />
        )}
      </Panel>
      <footer className="welcome-actions">
        <Button onClick={onBack}>{t.back}</Button>
        <Button variant="primary" onClick={onNext}>
          {t.next}
        </Button>
      </footer>
    </>
  );
}

function Try({ model, onBack, onDone }: { model: Model; onBack: () => void; onDone: () => void }) {
  const text = useText();
  const t = text.welcome;
  const words = useWords();
  const { library, run } = useDesk();
  const [busy, setBusy] = useState(false);
  const [trial, setTrial] = useState<Trial | null>(null);
  const start = async () => {
    setBusy(true);
    setTrial((await run(() => library.trySample(model.id))) ?? null);
    setBusy(false);
  };
  return (
    <>
      <PageHeader title={t.sampleTitle} description={t.sampleDescription} />
      <Arriving model={model} />
      <Panel title={model.name}>
        {model.state !== "installed" && <p className="quiet">{t.waiting}</p>}
        <div>
          <Button variant="strong" icon="play" busy={busy} disabled={model.state !== "installed"} onClick={start}>
            {t.run}
          </Button>
        </div>
        {busy && <Loading label={t.running} lines={2} />}
        {trial && (
          <>
            <h3 className="text-small quiet-title">{t.result}</h3>
            <p className="text-transcript" lang="en">
              {trial.text}
            </p>
            <Notice tone={trial.right ? "positive" : "warning"} title={trial.right ? t.right : t.wrong}>
              {trial.right
                ? fill(t.rightBody, { time: words.duration((trial.took / trial.sound) * 3_600_000) })
                : t.wrongBody}
            </Notice>
          </>
        )}
      </Panel>
      <footer className="welcome-actions">
        <Button onClick={onBack}>{t.back}</Button>
        <Button variant="primary" onClick={onDone}>
          {t.finish}
        </Button>
      </footer>
    </>
  );
}
