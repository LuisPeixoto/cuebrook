import { Button, Chip, DataTable, fill, Notice, Panel, Progress, Select, Toggle } from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { UpdatePlan } from "../lib/plugins.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

declare const __VERSION__: string;

export const useUpdates = () => useRead((library) => library.readUpdates(), "updates", "updates");

/** The button of the page. It says what it found, also when it is nothing. */
export function LookForUpdates() {
  const t = useText().updates;
  const { library, run } = useDesk();
  const { value } = useUpdates();
  const [busy, setBusy] = useState(false);
  if (!value?.signed) return <Button onClick={() => run(() => library.openPage("releases"))}>{t.seeReleases}</Button>;
  return (
    <Button
      variant="strong"
      busy={busy}
      onClick={async () => {
        setBusy(true);
        await run(() => library.lookForUpdates());
        setBusy(false);
      }}
    >
      {t.look}
    </Button>
  );
}

export function Updates() {
  const text = useText();
  const t = text.updates;
  const words = useWords();
  const { library, run, live } = useDesk();
  const { value, problem, again } = useUpdates();
  const [busy, setBusy] = useState<string | null>(null);
  if (!value) return <Reading problem={problem} />;
  const { app, plan, components } = value;
  const act = async (what: string, work: () => Promise<void>) => {
    setBusy(what);
    await run(work);
    setBusy(null);
    again();
  };
  const change = (part: Partial<UpdatePlan>) =>
    act("plan", () =>
      library.setUpdatePlan({ look: plan.look, components: plan.components, channel: plan.channel, ...part }),
    );
  const nameOf = (one: { id: string; name: string }) => (one.id === "geopolitics" ? t.glossary : one.name);
  // The glossary has a date in the place of a number.
  const numberOf = (number: string) => (/^\d{4}-/.test(number) ? words.date(Date.parse(`${number}T12:00`)) : number);
  const arrived = live.models["update app"];
  return (
    <>
      {!value.signed && (
        <Notice tone="info" title={t.unsigned}>
          {t.unsignedBody}
        </Notice>
      )}
      {app ? (
        <Panel title={fill(app.ready ? t.ready : t.found, { version: app.version })}>
          <p>{words.inLanguage(app.notes)}</p>
          {app.size === null ? (
            <p className="quiet text-small">{t.byHand}</p>
          ) : (
            <p className="quiet text-small">
              {fill(app.ready ? t.checked : t.toBring, { size: words.size(app.size) })}
            </p>
          )}
          {busy === "app" && app.size && (
            <Progress label={fill(t.bringing, { version: app.version })} value={((arrived ?? 0) / app.size) * 100} />
          )}
          <div className="cb-row">
            <Button onClick={() => run(() => library.openPage("releases"))}>{t.seeAll}</Button>
            {app.size !== null && !app.ready && (
              <Button
                variant="primary"
                busy={busy === "app"}
                onClick={() => void act("app", () => library.bringUpdate())}
              >
                {t.bring}
              </Button>
            )}
            {app.ready && (
              <>
                <Button onClick={() => void act("wait", () => library.installUpdate(false, !app.waiting))}>
                  {app.waiting ? t.notNow : t.onClose}
                </Button>
                <Button
                  variant="primary"
                  busy={busy === "now"}
                  onClick={() => void act("now", () => library.installUpdate(true, true))}
                >
                  {t.now}
                </Button>
              </>
            )}
          </div>
          {app.waiting && <p role="status">{t.waiting}</p>}
        </Panel>
      ) : (
        value.signed && (
          <Panel title={fill(t.current, { version: __VERSION__ })}>
            <p className="quiet">{value.looked ? fill(t.looked, { when: words.when(value.looked) }) : t.neverLooked}</p>
          </Panel>
        )
      )}
      <Panel title={t.components}>
        <DataTable
          caption={t.components}
          minWidth={620}
          rows={components}
          rowKey={(one) => one.id}
          columns={[
            { id: "name", label: text.about.component, width: 30, render: nameOf },
            { id: "installed", label: t.installed, width: 18, render: (one) => numberOf(one.installed) },
            {
              id: "available",
              label: t.available,
              width: 18,
              render: (one) => numberOf(one.available ?? one.installed),
            },
            {
              id: "state",
              label: t.state,
              width: 18,
              render: (one) =>
                one.available ? (
                  <Chip tone="info">{t.update}</Chip>
                ) : (
                  <Chip tone="positive">{one.ready ? t.nextTime : t.upToDate}</Chip>
                ),
            },
            {
              id: "act",
              label: "",
              width: 16,
              align: "end",
              render: (one) =>
                one.available && (
                  <Button
                    busy={busy === one.id}
                    disabled={!!busy}
                    onClick={() => void act(one.id, () => library.bringComponent(one.id))}
                  >
                    {t.update}
                  </Button>
                ),
            },
          ]}
        />
        <p className="quiet text-small">{t.componentsHint}</p>
      </Panel>
      <Panel title={t.preferences}>
        <Toggle
          label={t.daily}
          hint={t.dailyHint}
          checked={plan.look}
          disabled={!value.signed}
          onChange={(look) => void change({ look })}
        />
        <Toggle
          label={t.silent}
          checked={plan.components}
          disabled={!value.signed}
          onChange={(components) => void change({ components })}
        />
        <Select
          label={t.channel}
          hint={t.channelHint}
          value={plan.channel}
          disabled={!value.signed}
          onChange={(event) => void change({ channel: event.target.value as UpdatePlan["channel"] })}
          options={(["stable", "preview"] as const).map((value) => ({ value, label: t.channels[value] }))}
        />
      </Panel>
      <Ready />
    </>
  );
}
