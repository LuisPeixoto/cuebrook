import {
  Button,
  Chip,
  DataTable,
  fill,
  KeyValues,
  MenuButton,
  Notice,
  PageHeader,
  Panel,
  Progress,
  Toggle,
  type Column,
  type MenuItem,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready, sentenceOf } from "../App.tsx";
import { RemoveModel } from "../dialogs/ModelDialogs.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Model } from "../lib/library.ts";
import { fileName } from "../lib/plugins.ts";
import { hrefOf } from "../lib/router.ts";
import type { Settings } from "../lib/settings.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { FoundModels } from "./Welcome.tsx";
import { useWords } from "../lib/words.ts";

export function Models({ settings, onChange }: { settings: Settings; onChange: (part: Partial<Settings>) => void }) {
  const text = useText();
  const t = text.models;
  const words = useWords();
  const { library, run, live } = useDesk();
  const { value, problem } = useRead((library) => library.readModels(), "models", "models");
  const [removing, setRemoving] = useState<Model | null>(null);
  const [checked, setChecked] = useState<{ good: boolean; name: string } | null>(null);
  if (!value) return <Reading problem={problem} />;

  const { models, own, hardware } = value;
  const installed = models.filter((model) => model.state === "installed");
  const chosen = settings.model ?? value.suggested;
  const suggested = models.find((model) => model.id === value.suggested)!;
  const total = [...installed, ...own].reduce((sum, model) => sum + model.size, 0);
  const verify = async (model: Model) => {
    const good = await run(() => library.verifyModel(model.id));
    if (good !== undefined) setChecked({ good, name: model.name });
  };
  const again = (model: Model) =>
    run(async () => {
      await library.removeModel(model.id);
      await library.downloadModel(model.id);
    });

  const columns: Column<Model>[] = [
    {
      id: "model",
      label: t.model,
      width: 28,
      render: (model) => (
        <span className="stacked">
          <a href={hrefOf({ page: "model", model: model.id })}>{model.name}</a>
          <small className="quiet">
            {fill(t.detail, {
              level: model.kind === "speech" ? t.levels[model.accuracy - 1] : t.kinds[model.kind],
              licence: model.licence,
            })}
          </small>
        </span>
      ),
    },
    { id: "size", label: t.size, width: 11, align: "end", render: (model) => words.size(model.size) },
    {
      id: "languages",
      label: t.languages,
      width: 10,
      render: (model) =>
        model.kind === "voices" || model.kind === "sound"
          ? t.anyLanguage
          : model.languages
            ? t.onlyEnglish
            : t.allLanguages,
    },
    {
      id: "memory",
      label: t.worksWith,
      width: 14,
      render: (model) => (
        <span className="stacked">
          {words.size(model.memory)}
          {!model.fits && <small className="quiet">{t.large}</small>}
        </span>
      ),
    },
    {
      id: "state",
      label: t.state,
      width: 19,
      render: (model) => {
        const bytes = live.models[model.id] ?? model.arriving;
        if (model.arriving !== null) {
          const percent = ((bytes ?? 0) / model.size) * 100;
          return <Progress size="sm" hideLabel label={model.name} value={percent} hint={`${words.number(percent)}%`} />;
        }
        if (model.problem) return <Chip tone="negative">{text.task.states.failed}</Chip>;
        if (model.state === "partial") {
          const percent = `${words.number(((model.bytes ?? 0) / model.size) * 100)}%`;
          return <Chip tone="warning">{fill(t.states.partial, { percent })}</Chip>;
        }
        if (model.state === "installed" && model.id === chosen) return <Chip tone="accent">{t.default}</Chip>;
        return (
          <Chip tone={({ absent: "neutral", installed: "positive", changed: "negative" } as const)[model.state]}>
            {t.states[model.state]}
          </Chip>
        );
      },
    },
    {
      id: "actions",
      label: "",
      width: 18,
      align: "end",
      render: (model) => <Actions model={model} />,
    },
  ];

  function Actions({ model }: { model: Model }) {
    if (model.arriving !== null)
      return <Button onClick={() => run(() => library.stopDownload(model.id))}>{t.pause}</Button>;
    if (model.state === "installed") {
      const items: MenuItem[] = [
        // The others are chosen where they are used.
        ...(model.id === chosen || model.kind !== "speech" ? [] : [{ id: "use", label: t.use }]),
        { id: "verify", label: t.verify },
        { id: "remove", label: t.remove, danger: true },
      ];
      return (
        <MenuButton
          name={model.name}
          items={items}
          onPick={(id) => {
            if (id === "use") onChange({ model: model.id });
            if (id === "verify") void verify(model);
            if (id === "remove") setRemoving(model);
          }}
        />
      );
    }
    if (model.state === "changed") return <Button onClick={() => again(model)}>{t.again}</Button>;
    return (
      <Button
        variant={model.state === "partial" ? "secondary" : "strong"}
        disabled={value!.offline}
        onClick={() => run(() => library.downloadModel(model.id))}
      >
        {model.state === "partial" ? t.resume : t.download}
      </Button>
    );
  }

  return (
    <>
      <PageHeader
        title={text.nav.models}
        description={fill(t.description, {
          count: words.number(installed.length + own.length),
          size: words.size(total),
        })}
        actions={
          <>
            <Button icon="cpu" href={hrefOf({ page: "benchmark" })}>
              {t.measure}
            </Button>
            <Button icon="up" onClick={() => run(() => library.importModel(t.import))}>
              {t.import}
            </Button>
          </>
        }
      />
      <FoundModels />
      {checked && (
        <Notice
          tone={checked.good ? "positive" : "negative"}
          title={fill(checked.good ? t.good : t.bad, { name: checked.name })}
          actions={<Button onClick={() => setChecked(null)}>{text.problems.close}</Button>}
        />
      )}
      {models
        .filter((model) => model.problem)
        .map((model) => (
          <Notice key={model.id} tone="negative" title={model.name}>
            {sentenceOf(model.problem!, text.failures)}
          </Notice>
        ))}
      <div className="with-side">
        <div className="stack">
          <div className="table-box">
            <DataTable
              caption={text.nav.models}
              columns={columns}
              rows={models}
              rowKey={(model) => model.id}
              selected={installed.some((model) => model.id === chosen) ? chosen : undefined}
              minWidth={820}
            />
          </div>
          {own.length > 0 && (
            <Panel title={t.own}>
              <KeyValues items={own.map((model) => ({ label: fileName(model.file), value: words.size(model.size) }))} />
            </Panel>
          )}
        </div>
        <div className="stack">
          <Panel title={t.suggestion}>
            <p>{fill(t.suggestionBody, { name: suggested.name })}</p>
            <KeyValues
              items={[
                { label: t.processor, value: hardware.processor },
                { label: t.cores, value: words.number(hardware.cores) },
                { label: t.memory, value: words.size(hardware.memory) },
                { label: t.freeMemory, value: words.size(hardware.freeMemory) },
                { label: t.freeDisk, value: words.size(value.free) },
              ]}
            />
          </Panel>
          <Panel title={t.downloads}>
            <p className="quiet text-small">{t.downloadsBody}</p>
            <Toggle
              label={t.offline}
              hint={t.offlineHint}
              checked={settings.offline === "yes"}
              onChange={(on) => onChange({ offline: on ? "yes" : "no" })}
            />
          </Panel>
        </div>
      </div>
      {removing && <RemoveModel model={removing} onClose={() => setRemoving(null)} />}
      <Ready />
    </>
  );
}
