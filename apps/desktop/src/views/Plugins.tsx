import {
  Button,
  Checkbox,
  Chip,
  DataTable,
  Dialog,
  EmptyState,
  fill,
  KeyValues,
  Notice,
  PageHeader,
  Panel,
  Segmented,
  Select,
  TextField,
  Toggle,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import { isNewer, needs, pluginKinds, type Allowed, type Offer, type Plugin, type PluginKind } from "../lib/plugins.ts";
import { hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

export function Plugins({ discover }: { discover: boolean }) {
  const text = useText();
  const t = text.plugins;
  const words = useWords();
  const { library, run } = useDesk();
  const { value: plugins, problem, again } = useRead((library) => library.readPlugins(), "plugins", "models");
  const offers = useRead((library) => library.readOffers(false), "offers", "models");
  const [tab, setTab] = useState(discover ? "discover" : "installed");
  const [kind, setKind] = useState("");
  const [picked, setPicked] = useState<string | null>(null);
  const [turning, setTurning] = useState<Plugin | null>(null);
  const [busy, setBusy] = useState(false);
  if (!plugins) return <Reading problem={problem} />;
  const shown = plugins.filter((one) => !kind || one.kinds.includes(kind as PluginKind));
  const selected = shown.find((one) => one.id === picked) ?? shown[0];
  const newer = (one: Plugin) =>
    offers.value?.find((offer) => offer.id === one.id && isNewer(offer.version, one.version));
  const kindsOf = (one: { kinds: PluginKind[] }) => one.kinds.map((id, at) => t.kinds[id][at ? 1 : 0]).join(", ");

  const install = async () => {
    const one = await run(() => library.installPlugin(t.choose));
    if (one) {
      setTab("installed");
      setKind("");
      setPicked(one.id);
    }
    again();
  };
  const turn = async (one: Plugin, on: boolean) => {
    // What it needs is asked once, before it works for the first time.
    if (on && one.needs.some((need) => !one.allowed[need])) return setTurning(one);
    await run(() => library.turnPlugin(one.id, on));
    again();
  };
  const bring = async (id: string) => {
    setBusy(true);
    const one = await run(() => library.bringPlugin(id));
    setBusy(false);
    if (one) {
      setTab("installed");
      setKind("");
      setPicked(one.id);
    }
    again();
  };
  const failed = plugins.filter((one) => one.trouble);
  return (
    <>
      <PageHeader
        title={t.title}
        description={fill(t.description, {
          installed: words.count(plugins.length, t.installedCount),
          active: words.count(plugins.filter((one) => one.on).length, t.activeCount),
        })}
        actions={
          <>
            <Button icon="book" onClick={() => run(() => library.openPage("plugins"))}>
              {t.guide}
            </Button>
            <Button variant="primary" icon="up" onClick={install}>
              {t.install}
            </Button>
          </>
        }
      />
      <div className="line">
        <span className="cb-row">
          <Segmented
            label={t.title}
            value={tab}
            onChange={setTab}
            options={[
              { value: "installed", label: t.installed },
              { value: "discover", label: t.discover },
            ]}
          />
          <Select
            label={t.kind}
            hideLabel
            value={kind}
            onChange={(event) => setKind(event.target.value)}
            options={[
              { value: "", label: t.allKinds },
              ...pluginKinds.map((id) => ({ value: id as string, label: t.kinds[id][0] })),
            ]}
          />
        </span>
        <span className="quiet text-small">{t.kindsHint}</span>
      </div>
      {tab === "discover" ? (
        <Discover
          offers={offers.value ?? null}
          kind={kind}
          kindsOf={kindsOf}
          plugins={plugins}
          busy={busy}
          onBring={(id) => void bring(id)}
          onAsked={offers.again}
        />
      ) : (
        <div className="with-side">
          <Panel>
            {plugins.length ? (
              <DataTable
                caption={t.installed}
                minWidth={600}
                rows={shown}
                rowKey={(one) => one.id}
                selected={selected?.id}
                onSelect={setPicked}
                empty={t.noneOfKind}
                columns={[
                  {
                    id: "name",
                    label: t.plugin,
                    width: 44,
                    render: (one) => (
                      <span className="two-lines">
                        <strong>{one.name}</strong>
                        {one.description && <small className="quiet">{one.description}</small>}
                      </span>
                    ),
                  },
                  { id: "kind", label: t.kind, width: 22, render: kindsOf },
                  {
                    id: "version",
                    label: t.version,
                    width: 22,
                    render: (one) => (
                      <span className="cb-row">
                        {one.version}
                        {!one.fits && <Chip tone="negative">{t.incompatible}</Chip>}
                      </span>
                    ),
                  },
                  {
                    id: "on",
                    label: t.active,
                    width: 12,
                    align: "end",
                    render: (one) => (
                      <Toggle
                        label={fill(t.turn, { name: one.name })}
                        hideLabel
                        checked={one.on}
                        disabled={!one.fits}
                        onChange={(on) => void turn(one, on)}
                      />
                    ),
                  },
                ]}
              />
            ) : (
              <EmptyState title={t.none} actions={<Button onClick={() => setTab("discover")}>{t.discover}</Button>}>
                {t.noneBody}
              </EmptyState>
            )}
          </Panel>
          <div className="stack">
            {selected && (
              <Details
                key={selected.id}
                plugin={selected}
                newer={newer(selected)}
                busy={busy}
                onUpdate={() => void bring(selected.id)}
                onChange={again}
              />
            )}
            {failed.map((one) => (
              <Panel key={one.id} title={one.trouble!.off ? t.stopped : t.failed}>
                <p>
                  {fill(one.trouble!.off ? t.stoppedBody : t.failedBody, {
                    name: one.name,
                    when: words.when(one.trouble!.at),
                  })}
                </p>
                <p className="quiet text-small">{fill(t.said, { why: one.trouble!.why || t.silence })}</p>
                <Button full href={hrefOf({ page: "settings", section: "diagnostics" })}>
                  {t.log}
                </Button>
              </Panel>
            ))}
          </div>
        </div>
      )}
      {turning && (
        <Permission
          plugin={turning}
          onClose={() => setTurning(null)}
          onAllow={async () => {
            const allowed = { ...turning.allowed };
            for (const need of turning.needs) allowed[need] = true;
            setTurning(null);
            await run(async () => {
              await library.allowPlugin(turning.id, allowed);
              await library.turnPlugin(turning.id, true);
            });
            again();
          }}
        />
      )}
      <Ready />
    </>
  );
}

/** Asks for everything that a plugin needs, in words, before it works for the first time. */
function Permission(props: { plugin: Plugin; onClose: () => void; onAllow: () => void }) {
  const { plugin, onClose, onAllow } = props;
  const text = useText();
  const t = text.plugins;
  return (
    <Dialog
      open
      onClose={onClose}
      title={fill(t.allowTitle, { name: plugin.name })}
      actions={
        <>
          <Button onClick={onClose}>{text.common.cancel}</Button>
          <Button variant="primary" onClick={onAllow}>
            {t.allow}
          </Button>
        </>
      }
    >
      <ul>
        {plugin.needs.map((need) => (
          <li key={need}>
            {t.needs[need]}
            {need === "internet" && `: ${plugin.hosts.join(", ")}`}
          </li>
        ))}
      </ul>
      {plugin.needs.includes("internet") && <Notice tone="warning" title={t.leaves} />}
      {!plugin.signer && <p className="quiet text-small">{t.unsignedBody}</p>}
      <p className="quiet text-small">{t.box}</p>
    </Dialog>
  );
}

function Details(props: { plugin: Plugin; newer?: Offer; busy: boolean; onUpdate: () => void; onChange: () => void }) {
  const { plugin, newer, busy, onUpdate, onChange } = props;
  const text = useText();
  const t = text.plugins;
  const { library, run } = useDesk();
  const [key, setKey] = useState("");
  const [removing, setRemoving] = useState(false);
  const act = async (work: () => Promise<void>) => {
    await run(work);
    onChange();
  };
  const missing = plugin.on && plugin.needs.some((need) => !plugin.allowed[need]);
  return (
    <Panel title={plugin.name}>
      <KeyValues
        items={[
          {
            label: t.version,
            value: newer ? fill(t.newer, { version: plugin.version, newer: newer.version }) : plugin.version,
          },
          { label: t.madeFor, value: fill(t.orNewer, { version: plugin.cuebrook }) },
          ...(plugin.author ? [{ label: t.author, value: plugin.author }] : []),
          { label: t.signature, value: plugin.signer ? t.signed : t.unsigned },
          ...(plugin.hosts.length ? [{ label: t.hosts, value: plugin.hosts.join(", ") }] : []),
        ]}
      />
      {!plugin.fits && <Notice tone="warning" title={fill(t.tooNew, { version: plugin.cuebrook })} />}
      <h3>{t.permissions}</h3>
      {needs.map((need) => (
        <Checkbox
          key={need}
          label={t.needs[need]}
          hint={plugin.needs.includes(need) ? undefined : t.notAsked}
          disabled={!plugin.needs.includes(need)}
          checked={plugin.allowed[need]}
          onChange={(on) => {
            const allowed: Allowed = { ...plugin.allowed, [need]: on };
            void act(() => library.allowPlugin(plugin.id, allowed));
          }}
        />
      ))}
      {missing && <Notice tone="warning" title={t.missing} />}
      {plugin.key && plugin.on && (
        <>
          <TextField
            label={plugin.key}
            type="password"
            autoComplete="off"
            spellCheck={false}
            hint={t.keyHint}
            placeholder={plugin.hasKey ? text.providers.keyReplace : text.providers.keyPlaceholder}
            value={key}
            onChange={(event) => setKey(event.target.value)}
          />
          <div className="cb-row">
            <Button
              variant="strong"
              disabled={!key.trim()}
              onClick={() => void act(() => library.setPluginKey(plugin.id, key)).then(() => setKey(""))}
            >
              {t.saveKey}
            </Button>
            {plugin.hasKey && (
              <Button onClick={() => void act(() => library.setPluginKey(plugin.id, ""))}>
                {text.providers.remove}
              </Button>
            )}
          </div>
        </>
      )}
      <div className="line">
        <Button variant="danger" onClick={() => setRemoving(true)}>
          {t.remove}
        </Button>
        {newer && (
          <Button variant="strong" busy={busy} onClick={onUpdate}>
            {t.update}
          </Button>
        )}
      </div>
      {removing && (
        <Dialog
          open
          onClose={() => setRemoving(false)}
          title={fill(t.removeTitle, { name: plugin.name })}
          actions={
            <>
              <Button onClick={() => setRemoving(false)}>{text.common.cancel}</Button>
              <Button variant="danger" onClick={() => void act(() => library.removePlugin(plugin.id))}>
                {t.remove}
              </Button>
            </>
          }
        >
          <p>{t.removeBody}</p>
        </Dialog>
      )}
    </Panel>
  );
}

function Discover(props: {
  offers: Offer[] | null;
  kind: string;
  kindsOf: (one: Offer) => string;
  plugins: Plugin[];
  busy: boolean;
  onBring: (id: string) => void;
  onAsked: () => void;
}) {
  const text = useText();
  const t = text.plugins;
  const words = useWords();
  const { library, run } = useDesk();
  const [asking, setAsking] = useState(false);
  const ask = async () => {
    setAsking(true);
    await run(() => library.readOffers(true));
    setAsking(false);
    props.onAsked();
  };
  const button = (
    <Button variant={props.offers ? "secondary" : "primary"} busy={asking} onClick={ask}>
      {props.offers ? t.askAgain : t.ask}
    </Button>
  );
  if (!props.offers) {
    return (
      <Panel>
        <EmptyState title={t.askTitle} actions={button}>
          {t.askBody}
        </EmptyState>
      </Panel>
    );
  }
  const rows = props.offers.filter((one) => !props.kind || one.kinds.includes(props.kind as PluginKind));
  return (
    <Panel title={t.discover} actions={button}>
      <DataTable
        caption={t.discover}
        minWidth={600}
        rows={rows}
        rowKey={(one) => one.id}
        empty={t.noOffers}
        columns={[
          {
            id: "name",
            label: t.plugin,
            width: 42,
            render: (one) => (
              <span className="two-lines">
                <strong>{one.name}</strong>
                <small className="quiet">{[one.description, one.author].filter(Boolean).join(". ")}</small>
              </span>
            ),
          },
          { id: "kind", label: t.kind, width: 20, render: props.kindsOf },
          { id: "version", label: t.version, width: 12, render: (one) => one.version },
          { id: "size", label: text.privacy.size, width: 12, render: (one) => words.size(one.size) },
          {
            id: "act",
            label: "",
            width: 14,
            align: "end",
            render: (one) => {
              const mine = props.plugins.find((plugin) => plugin.id === one.id);
              if (mine && !isNewer(one.version, mine.version)) return <Chip tone="positive">{t.here}</Chip>;
              return (
                <Button disabled={props.busy} onClick={() => props.onBring(one.id)}>
                  {mine ? t.update : t.bring}
                </Button>
              );
            },
          },
        ]}
      />
      <p className="quiet text-small">{t.discoverHint}</p>
    </Panel>
  );
}
