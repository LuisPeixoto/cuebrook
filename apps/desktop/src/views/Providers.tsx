import { Button, Chip, DataTable, fill, KeyValues, PageHeader, Panel, Progress, TextField } from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Provider } from "../lib/library.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

export function Providers() {
  const text = useText();
  const t = text.providers;
  const words = useWords();
  const { value, problem, again } = useRead((library) => library.readProviders(), "providers");
  const [chosen, setChosen] = useState("openai");
  if (!value) return <Reading problem={problem} />;
  const nameOf = (one: Provider) => one.name || t.compatible;
  const selected = value.find((one) => one.id === chosen) ?? value[0];
  const counted = value.filter((one) => one.hasKey && (one.price !== null || one.textPrice !== null));
  return (
    <>
      <PageHeader title={t.title} description={t.description} />
      <div className="with-side">
        <div className="stack">
          <Panel title={t.connected}>
            <DataTable
              caption={t.connected}
              minWidth={620}
              rows={value}
              rowKey={(one) => one.id}
              selected={selected.id}
              onSelect={setChosen}
              columns={[
                { id: "provider", label: t.provider, width: 32, render: nameOf },
                {
                  id: "key",
                  label: t.key,
                  width: 22,
                  render: (one) => (
                    <Chip tone={one.hasKey ? "positive" : "neutral"}>{one.hasKey ? t.keys.saved : t.keys.none}</Chip>
                  ),
                },
                {
                  id: "spent",
                  label: t.spent,
                  width: 24,
                  align: "end",
                  render: (one) => (one.price === null && one.textPrice === null ? t.unknown : words.money(one.spent)),
                },
                {
                  id: "limit",
                  label: t.limit,
                  width: 22,
                  align: "end",
                  render: (one) => (one.price === null && one.textPrice === null ? t.unknown : words.money(one.limit)),
                },
              ]}
            />
          </Panel>
          {counted.length > 0 && (
            <Panel title={t.spent}>
              {counted.map((one) => (
                <Progress
                  key={one.id}
                  size="sm"
                  label={nameOf(one)}
                  detail={fill(text.task.memoryOf, { used: words.money(one.spent), total: words.money(one.limit) })}
                  tone={one.spent > one.limit * 0.8 ? "warning" : "info"}
                  value={one.limit ? Math.min(100, (one.spent / one.limit) * 100) : 100}
                />
              ))}
              <p className="quiet text-small">{t.priceDate}</p>
            </Panel>
          )}
          <Panel title={t.what}>
            <p>{t.whatBody}</p>
          </Panel>
        </div>
        <Configure key={selected.id} provider={selected} name={nameOf(selected)} onChange={again} />
      </div>
      <Ready />
    </>
  );
}

function Configure({ provider, name, onChange }: { provider: Provider; name: string; onChange: () => void }) {
  const text = useText();
  const t = text.providers;
  const words = useWords();
  const { library, run } = useDesk();
  const [key, setKey] = useState("");
  const [model, setModel] = useState(provider.model);
  const [textModel, setTextModel] = useState(provider.textModel);
  const [address, setAddress] = useState(provider.address);
  const [limit, setLimit] = useState(String(provider.limit / 1e6));
  const [said, setSaid] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const compatible = provider.id === "compatible";
  const priced = provider.price !== null || provider.textPrice !== null;
  const dollars = Number(limit.replace(",", "."));
  const good = Number.isFinite(dollars) && dollars >= 0 && (!compatible || address.trim() !== "");

  const save = async () => {
    await library.setProvider(provider.id, model, textModel, address, Math.round(dollars * 1e6));
    if (key.trim()) await library.saveKey(provider.id, key);
    // From here on the key lives in the keychain, and not in this page.
    setKey("");
    onChange();
  };
  const act = async (work: () => Promise<string | null>) => {
    setBusy(true);
    setSaid(null);
    setSaid((await run(work)) ?? null);
    setBusy(false);
  };
  return (
    <Panel title={name}>
      {compatible && (
        <TextField
          label={t.address}
          hint={t.addressHint}
          value={address}
          onChange={(event) => setAddress(event.target.value)}
        />
      )}
      <TextField
        label={t.key}
        type="password"
        autoComplete="off"
        spellCheck={false}
        hint={t.keyHint}
        placeholder={provider.hasKey ? t.keyReplace : t.keyPlaceholder}
        value={key}
        onChange={(event) => setKey(event.target.value)}
      />
      {provider.transcribes && (
        <TextField
          label={t.model}
          hint={t.modelHint}
          value={model}
          maxLength={200}
          onChange={(event) => setModel(event.target.value)}
        />
      )}
      {provider.translates && (provider.textModel || compatible) && (
        <TextField
          label={t.textModel}
          hint={t.textModelHint}
          value={textModel}
          maxLength={200}
          onChange={(event) => setTextModel(event.target.value)}
        />
      )}
      {priced && (
        <>
          <TextField
            label={t.monthly}
            hint={t.monthlyHint}
            inputMode="decimal"
            value={limit}
            onChange={(event) => setLimit(event.target.value)}
          />
          <KeyValues
            items={[
              ...(provider.price === null ? [] : [{ label: t.price, value: words.money(provider.price * 60) }]),
              ...(provider.textPrice === null ? [] : [{ label: t.textPrice, value: words.money(provider.textPrice) }]),
            ]}
          />
        </>
      )}
      {provider.transcribes && !provider.wordTimes && <p className="quiet text-small">{t.noTimes}</p>}
      {provider.transcribes && !provider.findsLanguage && <p className="quiet text-small">{t.needsLanguage}</p>}
      <div className="cb-row">
        <Button variant="primary" busy={busy} disabled={!good} onClick={() => act(async () => (await save(), t.saved))}>
          {text.common.save}
        </Button>
        <Button
          variant="strong"
          busy={busy}
          disabled={!good || !(provider.hasKey || key.trim() || compatible)}
          onClick={() =>
            act(async () => {
              await save();
              const time = await library.testProvider(provider.id);
              return fill(t.answered, { time: words.number(time / 1000, 1) });
            })
          }
        >
          {t.test}
        </Button>
        {provider.hasKey && (
          <Button
            variant="danger"
            onClick={() =>
              act(async () => {
                await library.removeKey(provider.id);
                onChange();
                return null;
              })
            }
          >
            {t.remove}
          </Button>
        )}
      </div>
      <p role="status" className="text-small">
        {said ?? <span className="quiet">{t.testHint}</span>}
      </p>
    </Panel>
  );
}
