import { Button, Dialog, fill, KeyValues, Notice, Progress, Select } from "@cuebrook/ui";
import { useState, type ReactNode } from "react";
import { useText } from "../lib/i18n/index.tsx";
import type { Mind, Model, Provider } from "../lib/library.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { usePlugins } from "../lib/use-plugins.ts";
import { useWords } from "../lib/words.ts";

/** Who gets a text that leaves: a service, or a plugin that uses the internet. */
type Away = Pick<Provider, "id" | "name" | "textPrice">;

export interface Minds {
  /** Null when there is no model and no service. */ mind: Mind | null;
  options: { value: string; label: string }[];
  value: string;
  choose: (value: string) => void;
  service?: Away;
}

/** Everything that can answer about a text: the models of this computer first, and then the services with a key. */
export function useMinds(start?: Mind | null): Minds {
  const text = useText();
  const models = useRead((library) => library.readModels(), "models", "models").value;
  const providers = useRead((library) => library.readProviders(), "providers").value;
  const [picked, setPicked] = useState(start ? (start.service ? `service ${start.service}` : start.model) : "");
  const local = models?.models.filter((one) => one.kind === "language" && one.state === "installed") ?? [];
  const services = providers?.filter((one) => one.writes && (one.hasKey || one.address)) ?? [];
  const plugins = usePlugins("ai");
  const options = [
    ...local.map((one) => ({ value: one.id, label: fill(text.mind.here, { name: one.name }) })),
    ...services.map((one) => ({ value: `service ${one.id}`, label: one.name || text.providers.compatible })),
    ...plugins.options.map(({ value, label }) => ({ value, label })),
  ];
  const value = options.some((one) => one.value === picked) ? picked : (options[0]?.value ?? "");
  const service = services.find((one) => value === `service ${one.id}`);
  const plugin = plugins.of(value);
  return {
    mind: !value ? null : service ? { model: service.textModel, service: service.id } : { model: value, service: null },
    options,
    value,
    choose: setPicked,
    service: service ?? (plugin && plugins.isAway(plugin) ? { ...plugin, textPrice: null } : undefined),
  };
}

export function MindSelect({ minds, label, hideLabel }: { minds: Minds; label?: string; hideLabel?: boolean }) {
  const text = useText();
  if (!minds.options.length) return <MissingModel kind="language" />;
  return (
    <Select
      label={label ?? text.mind.label}
      hideLabel={hideLabel}
      value={minds.value}
      onChange={(event) => minds.choose(event.target.value)}
      options={minds.options}
    />
  );
}

/** What is missing, with the way to get it. Nothing is shown when the model is here. */
export function MissingModel({ kind, title }: { kind: Model["kind"]; title?: string }) {
  const text = useText();
  const words = useWords();
  const { library, run, live } = useDesk();
  const models = useRead((library) => library.readModels(), "models", "models").value;
  const model = models?.models.find((one) => one.kind === kind);
  if (!models || !model || model.state === "installed") return null;
  if (model.arriving !== null)
    return <Progress label={model.name} value={((live.models[model.id] ?? model.arriving) / model.size) * 100} />;
  return (
    <Notice
      tone="info"
      title={title ?? text.mind.missing}
      actions={
        <Button variant="strong" disabled={models.offline} onClick={() => run(() => library.downloadModel(model.id))}>
          {text.models.download}
        </Button>
      }
    >
      {fill(text.mind.missingBody, { size: words.size(model.size) })}
    </Notice>
  );
}

/** Asks before a text leaves this computer, or something else that `what` says. With a model that is here, there is nothing to ask. */
export function useSending(): {
  ask: (services: (Away | undefined)[], letters: number, go: () => void, what?: string) => void;
  dialog: ReactNode;
} {
  const text = useText();
  const words = useWords();
  const [asked, setAsked] = useState<{ services: Away[]; letters: number; go: () => void; what?: string } | null>(null);
  const names = asked?.services.map((one) => one.name || text.providers.compatible).join(", ");
  const priced = asked?.services.every((one) => one.textPrice !== null);
  const cost = asked?.services.reduce((sum, one) => sum + (asked.letters * (one.textPrice ?? 0)) / 1e6, 0) ?? 0;
  return {
    ask: (list, letters, go, what) => {
      const services = list
        .filter((one) => !!one)
        .filter((one, at, all) => all.findIndex((two) => two.id === one.id) === at);
      if (services.length) setAsked({ services, letters, go, what });
      else go();
    },
    dialog: asked && (
      <Dialog
        open
        onClose={() => setAsked(null)}
        title={fill(asked.what ? text.transcribe.sendTitle : text.mind.sendTitle, { name: names! })}
        actions={
          <>
            <Button onClick={() => setAsked(null)}>{text.common.cancel}</Button>
            <Button variant="primary" onClick={() => (setAsked(null), asked.go())}>
              {text.transcribe.send}
            </Button>
          </>
        }
      >
        <KeyValues
          items={[
            { label: text.transcribe.sends, value: asked.what ?? text.mind.sends },
            { label: text.transcribe.keeps, value: text.mind.keeps },
            { label: text.transcribe.estimate, value: priced ? words.money(cost) : text.transcribe.noPrice },
          ]}
        />
        {priced && <p className="quiet text-small">{text.providers.priceDate}</p>}
      </Dialog>
    ),
  };
}
