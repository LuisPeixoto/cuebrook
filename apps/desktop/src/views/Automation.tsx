import { Button, Checkbox, CodeBlock, Notice, Panel, Select, TextField, Toggle } from "@cuebrook/ui";
import { useRef, useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { AutomationPlan, WatchPlan } from "../lib/plugins.ts";
import { presets, sameAs, type Ready as Preset } from "../lib/treatment.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

const CALLS = `POST /v1/transcriptions
GET  /v1/tasks/{id}
GET  /v1/projects/{id}/subtitles?lang=pt-BR`;

export function Automation() {
  const text = useText();
  const t = text.automation;
  const words = useWords();
  const { library, run } = useDesk();
  const { value: read, problem, again } = useRead((library) => library.readAutomation(), "automation");
  /** What was asked and is not read back yet. A second click that comes before the answer starts from here, and a new reading takes its place. */
  const asked = useRef<{ plan: AutomationPlan; over: unknown } | null>(null);
  const [shown, setShown] = useState<typeof asked.current>(null);
  const projects = useRead((library) => library.read(), "library").value?.projects;
  const [port, setPort] = useState<string | null>(null);
  const [said, setSaid] = useState("");
  if (!read) return <Reading problem={problem} />;
  const value = shown?.over === read ? { ...read, ...shown.plan } : read;
  const act = async (work: () => Promise<unknown>) => {
    setSaid("");
    await run(work);
    again();
  };
  const change = async (part: (now: AutomationPlan) => Partial<AutomationPlan>) => {
    const { api, port, watch } = asked.current?.over === read ? asked.current.plan : read;
    // What is made by itself has its names in the language of the interface.
    const now = { api, port, watch, project: t.inbox, person: text.speakers.unnamed };
    const mine = { plan: { ...now, ...part(now) }, over: read };
    asked.current = mine;
    setShown(mine);
    setSaid("");
    await run(() => library.setAutomation(mine.plan));
    // The last one reads for all of them.
    if (asked.current === mine) again();
  };
  const watch = (part: Partial<WatchPlan>) => change((now) => ({ watch: { ...now.watch, ...part } }));
  const typed = port ?? String(value.port);
  const good = /^\d{4,5}$/.test(typed) && Number(typed) >= 1024 && Number(typed) <= 65_535;
  const copy = (what: string, done: string) =>
    navigator.clipboard.writeText(what).then(
      () => setSaid(done),
      () => setSaid(""),
    );
  const { command } = value;
  const treatment = value.watch.treatment;
  const preset = treatment && (Object.keys(presets) as Preset[]).find((one) => sameAs(presets[one], treatment));
  return (
    <div className="settings-pair">
      <div className="stack">
        <Panel title={t.commandLine}>
          {command.path ? (
            <Toggle
              label={t.installCommand}
              hint={command.path}
              checked={command.installed}
              onChange={(on) => void act(() => library.setCommand(on))}
            />
          ) : (
            <p className="quiet">{t.noCommand}</p>
          )}
          {command.installed && !command.found && <Notice tone="warning" title={t.notFound} />}
          <CodeBlock label={t.example}>{t.exampleText}</CodeBlock>
          <CodeBlock label={t.answer}>{t.answerText}</CodeBlock>
          <div className="cb-row">
            <Button icon="copy" onClick={() => void copy(t.exampleText, t.copied)}>
              {t.copyExample}
            </Button>
            <Button icon="book" onClick={() => run(() => library.openPage("command-line"))}>
              {t.open}
            </Button>
          </div>
        </Panel>
        <Panel title={t.watched}>
          <Toggle
            label={t.watch}
            hint={t.watchHint}
            checked={value.watch.on}
            disabled={!value.watch.folder}
            onChange={(on) => void watch({ on })}
          />
          {value.watchProblem && value.watch.on && <Notice tone="warning" title={t.folderLeft} />}
          <TextField label={t.folder} readOnly value={value.watch.folder ?? ""} placeholder={t.noFolder} />
          <div>
            <Button icon="folder" onClick={() => void act(() => library.chooseWatchedFolder(t.chooseFolder))}>
              {t.chooseFolder}
            </Button>
          </div>
          <Select
            label={t.preset}
            value={preset ?? (treatment ? "own" : "")}
            onChange={(event) => void watch({ treatment: presets[event.target.value as Preset] ?? null })}
            options={[
              { value: "", label: t.noPreset },
              ...(treatment && !preset ? [{ value: "own", label: text.audio.custom }] : []),
              ...(Object.keys(presets) as Preset[]).map((one) => ({ value: one, label: text.audio.presets[one] })),
            ]}
          />
          <Select
            label={t.project}
            value={value.watch.project ?? ""}
            onChange={(event) => void watch({ project: event.target.value || null })}
            options={[
              { value: "", label: t.inbox },
              ...(projects ?? [])
                .filter((one) => one.shelf.shelf === "active" && one.name !== t.inbox)
                .map((one) => ({ value: one.id, label: one.name })),
            ]}
          />
          <Checkbox
            label={text.transcribe.voices}
            checked={value.watch.speakers}
            onChange={(speakers) => void watch({ speakers })}
          />
          <h3>{t.translateTo}</h3>
          <div className="languages" role="group" aria-label={t.translateTo}>
            {["pt-BR", "en", "es", "fr", "de", "it"].map((code) => (
              <Checkbox
                key={code}
                label={words.language(code)}
                checked={value.watch.translate.includes(code)}
                onChange={(on) =>
                  void watch({
                    translate: on
                      ? [...value.watch.translate, code]
                      : value.watch.translate.filter((one) => one !== code),
                  })
                }
              />
            ))}
          </div>
          <p className="quiet text-small">{t.translateHint}</p>
        </Panel>
      </div>
      <div className="stack">
        <Panel title={t.api}>
          <Toggle
            label={t.turnApi}
            hint={t.apiHint}
            checked={value.api}
            onChange={(api) => void change(() => ({ api }))}
          />
          {value.api && value.problem && <Notice tone="warning" title={t.apiProblem} />}
          <div className="pair">
            <TextField label={t.address} readOnly value="127.0.0.1" />
            <TextField
              label={t.port}
              inputMode="numeric"
              value={typed}
              error={good ? undefined : t.badPort}
              onChange={(event) => setPort(event.target.value)}
              onBlur={() => {
                if (good && Number(typed) !== value.port)
                  void change(() => ({ port: Number(typed) })).then(() => setPort(null));
              }}
            />
          </div>
          {value.api && value.hasPassword && (
            <>
              <TextField label={t.password} type="password" readOnly value={"•".repeat(14)} hint={t.passwordHint} />
              <div className="cb-row">
                <Button onClick={() => void act(() => library.renewPassword()).then(() => setSaid(t.renewed))}>
                  {t.renew}
                </Button>
                <Button
                  icon="copy"
                  onClick={() =>
                    void run(async () => {
                      await copy(await library.readPassword(), t.passwordCopied);
                    })
                  }
                >
                  {t.copy}
                </Button>
              </div>
            </>
          )}
          <CodeBlock label={t.calls}>{CALLS}</CodeBlock>
          <div>
            <Button icon="book" onClick={() => run(() => library.openPage("local-api"))}>
              {t.open}
            </Button>
          </div>
        </Panel>
        <Panel title={t.make}>
          <p>{t.makeBody}</p>
          <CodeBlock label={t.make}>{t.makeText}</CodeBlock>
          <div>
            <Button icon="book" onClick={() => run(() => library.openPage("plugins"))}>
              {t.open}
            </Button>
          </div>
        </Panel>
        <p role="status" className="quiet text-small">
          {said}
        </p>
      </div>
      <Ready />
    </div>
  );
}
