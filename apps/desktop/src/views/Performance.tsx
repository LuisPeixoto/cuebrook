import { Button, Chip, DataTable, fill, KeyValues, Panel, RadioCards, Select, Slider, Toggle } from "@cuebrook/ui";
import { useRef, useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Proof } from "../lib/library.ts";
import type { Settings } from "../lib/settings.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

export function Performance(props: { settings: Settings; onChange: (part: Partial<Settings>) => void }) {
  const { settings, onChange } = props;
  const text = useText();
  const t = text.performance;
  const words = useWords();
  const { library, run } = useDesk();
  const { value, problem, again } = useRead((library) => library.readAcceleration(), "acceleration", "tasks");
  const hardware = useRead((library) => library.readHardware(), "hardware").value;
  const models = useRead((library) => library.readModels(), "models", "models").value;
  const [moving, setMoving] = useState<number | null>(null);
  const last = useRef<Promise<unknown>>(Promise.resolve());
  const [forgotten, setForgotten] = useState(false);
  if (!value || !hardware) return <Reading problem={problem} />;

  // One after the other: while the slider moves there are many, and the last one has to be the one that stays.
  const set = (allowed: boolean, cores: number | null) => {
    const mine = last.current.then(() => run(() => library.setAcceleration(allowed, cores)));
    last.current = mine;
    return mine.then(() => {
      if (last.current !== mine) return;
      setMoving(null);
      again();
    });
  };
  const cores = moving ?? value.cores ?? value.automaticCores;
  const time = (milliseconds: number) => fill(t.seconds, { time: words.number(milliseconds / 1000, 1) });
  const resultOf = (proof: Proof) => {
    if (proof.fell) return "fell";
    if (!proof.right) return "wrong";
    return proof.card !== null && proof.card < proof.processor ? "used" : "slow";
  };
  return (
    <>
      <Panel title={t.computer}>
        <KeyValues
          items={[
            { label: t.processor, value: `${hardware.processor}, ${fill(t.cores, { count: hardware.cores })}` },
            {
              label: t.memory,
              value: `${words.size(hardware.memory)}, ${fill(t.used, { size: words.size(hardware.memory - hardware.freeMemory) })}`,
            },
            {
              label: t.card,
              value: value.device ? `${value.device.name}, ${words.size(value.device.memory)}` : t.noCard,
            },
          ]}
        />
      </Panel>
      <div className="settings-pair">
        <Panel title={t.acceleration}>
          {value.device ? (
            <>
              <RadioCards
                label={t.acceleration}
                hideLabel
                value={value.allowed ? "automatic" : "processor"}
                onChange={(choice) => void set(choice === "automatic", value.cores)}
                options={[
                  { value: "automatic", label: t.automatic, hint: t.automaticHint },
                  { value: "processor", label: t.onlyProcessor, hint: t.onlyProcessorHint },
                ]}
              />
              <p className="quiet text-small">{t.fallback}</p>
            </>
          ) : (
            <p>{t.noCardHint}</p>
          )}
        </Panel>
        <Panel title={t.limits}>
          <Select
            label={t.tasks}
            hint={t.tasksHint}
            value={String(value.tasks)}
            options={Array.from({ length: value.mostTasks }, (_, at) => ({
              value: String(at + 1),
              label: String(at + 1),
            }))}
            onChange={async (event) => {
              const tasks = Number(event.target.value);
              await run(() => library.setTasks(tasks));
              again();
            }}
          />
          <Toggle
            label={t.ownCores}
            hint={t.ownCoresHint}
            checked={value.cores !== null}
            onChange={(on) => void set(value.allowed, on ? value.automaticCores : null)}
          />
          <Slider
            label={t.taskCores}
            min={1}
            max={value.mostCores}
            value={cores}
            disabled={value.cores === null}
            format={(used) => fill(t.ofCores, { used, total: value.mostCores })}
            onChange={(next) => {
              setMoving(next);
              void set(value.allowed, next);
            }}
          />
        </Panel>
      </div>
      <Panel title={t.energy}>
        <Toggle
          label={t.awake}
          hint={t.awakeHint}
          checked={settings.awake === "yes"}
          onChange={(on) => onChange({ awake: on ? "yes" : "no" })}
        />
      </Panel>
      {value.device && (
        <Panel
          title={t.proofs}
          actions={
            value.proofs.length > 0 && (
              <Button
                onClick={async () => {
                  await run(() => library.forgetProofs());
                  setForgotten(true);
                  again();
                }}
              >
                {t.again}
              </Button>
            )
          }
        >
          <DataTable
            caption={t.proofs}
            dense
            rows={value.proofs}
            rowKey={(proof) => `${proof.device} ${proof.model}`}
            empty={t.none}
            columns={[
              {
                id: "model",
                label: t.model,
                width: 32,
                render: (proof) => models?.models.find((model) => model.id === proof.model)?.name ?? proof.model,
              },
              {
                id: "card",
                label: t.onCard,
                width: 20,
                align: "end",
                render: (proof) => (proof.card === null ? t.unfinished : time(proof.card)),
              },
              {
                id: "processor",
                label: t.onProcessor,
                width: 24,
                align: "end",
                render: (proof) => time(proof.processor),
              },
              {
                id: "result",
                label: t.result,
                width: 24,
                render: (proof) => (
                  <Chip
                    tone={
                      { used: "positive", wrong: "warning", fell: "warning", slow: "neutral" }[
                        resultOf(proof)
                      ] as "neutral"
                    }
                  >
                    {t.results[resultOf(proof)]}
                  </Chip>
                ),
              },
            ]}
          />
          <p role="status" className="quiet text-small">
            {forgotten ? t.forgotten : t.proofsHint}
          </p>
        </Panel>
      )}
      <Ready />
    </>
  );
}
