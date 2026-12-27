import {
  Button,
  Checkbox,
  EmptyState,
  fill,
  FoundRow,
  IconButton,
  Panel,
  Select,
  Slider,
  TextField,
} from "@cuebrook/ui";
import { useRef, useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useKeys } from "../../lib/desk-settings.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { Match, Query, Where } from "../../lib/library.ts";
import { go, hrefOf } from "../../lib/router.ts";
import { useShortcuts } from "../../lib/shortcuts.ts";
import { useSound } from "../../lib/sound.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";

const nothing = { speaker: "", state: "", below: 100 };

/** Finds a word in a file or in a project, and puts another one in its place after a person looked at each one. */
export function Find({ media, query }: { media: string; query: URLSearchParams }) {
  const text = useText();
  const t = text.find;
  const e = text.editor;
  const words = useWords();
  const { library, run } = useDesk();
  const main = useRead((library) => library.mainLayer(media), `main ${media}`, "library", "tasks");
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library").value;
  const layer = query.get("layer") ?? main.value;
  const [asked, setAsked] = useState<Query>({ text: query.get("q") ?? "", case: false, whole: true, similar: false });
  const [other, setOther] = useState(query.get("with") ?? "");
  const [where, setWhere] = useState<"layer" | "project">(query.get("in") === "project" ? "project" : "layer");
  const [only, setOnly] = useState(nothing);
  const [off, setOff] = useState<ReadonlySet<string>>(new Set());
  const [said, setSaid] = useState("");
  const sound = useSound(media);
  const place: Where | null =
    where === "project"
      ? file
        ? { in: "project", id: file.project }
        : null
      : layer
        ? { in: "layer", id: layer }
        : null;
  const found = useRead(
    async (library) => (place && asked.text.trim() ? library.findText(place, asked) : []),
    `find ${JSON.stringify([place, asked])}`,
    "text",
    "library",
  );
  // The rows that were there stay until the new ones come.
  const last = useRef<Match[]>([]);
  const all = found.value ?? last.current;
  if (found.value) last.current = found.value;
  const people = useRead(
    async (library) => {
      const files = [...new Set(all.map((one) => one.media))];
      return (await Promise.all(files.map((one) => library.readSpeakers(one)))).flat();
    },
    `people ${all.map((one) => one.media).join()}`,
    "library",
  ).value;
  const back = () => go({ page: "media", media, step: "transcript" });
  useShortcuts(useKeys(), { find: back, playPause: () => sound.toggle() });
  if (main.value === undefined) return <Reading problem={main.problem} />;

  const key = (one: Match) => `${one.layer} ${one.segment.id}`;
  const shown = all.filter(({ segment }) => {
    const state = segment.locked ? "approved" : segment.reviewed ? "reviewed" : "pending";
    const sure = segment.words.length ? Math.min(...segment.words.map((word) => word.confidence)) * 100 : 100;
    return (
      (!only.speaker || segment.speaker === only.speaker) &&
      (!only.state || state === only.state) &&
      (only.below >= 100 || sure < only.below)
    );
  });
  const on = shown.filter((one) => !one.segment.locked && !off.has(key(one)));
  const hits = (list: Match[]) => list.reduce((sum, one) => sum + one.pieces.filter((piece) => piece.hit).length, 0);
  const replace = (list: Match[]) =>
    run(async () => {
      const count = await library.replaceText(
        asked,
        other,
        list.map((one) => [one.layer, one.segment.id]),
      );
      setSaid(words.count(count, t.done));
    });
  const box = (name: "case" | "whole" | "similar", hint?: string) => (
    <Checkbox
      label={t[name]}
      hint={hint}
      checked={asked[name]}
      onChange={(value) => setAsked({ ...asked, [name]: value })}
    />
  );
  return (
    <>
      <h1 className="cb-hidden">{t.title}</h1>
      <div className="with-side side-first">
        <div className="stack">
          <Panel title={t.title}>
            <TextField
              label={t.search}
              autoFocus
              value={asked.text}
              onChange={(event) => {
                setSaid("");
                setAsked({ ...asked, text: event.target.value });
              }}
            />
            <TextField label={t.with} value={other} onChange={(event) => setOther(event.target.value)} />
            {box("case")}
            {box("whole")}
            {box("similar", t.similarHint)}
            <Select
              label={t.where}
              value={where}
              onChange={(event) => setWhere(event.target.value as "layer")}
              options={(["layer", "project"] as const).map((value) => ({ value, label: t.places[value] }))}
            />
            <div className="line">
              <Button onClick={back}>{t.back}</Button>
              <Button variant="primary" disabled={!on.length || !other} onClick={() => replace(on)}>
                {fill(t.replace, { count: words.number(hits(on)) })}
              </Button>
            </div>
          </Panel>
          <Panel title={t.filters}>
            <Select
              label={e.speaker}
              value={only.speaker}
              onChange={(event) => setOnly({ ...only, speaker: event.target.value })}
              options={[
                { value: "", label: e.allSpeakers },
                ...(people ?? []).map((one) => ({ value: one.id, label: one.name })),
              ]}
            />
            <Select
              label={e.state}
              value={only.state}
              onChange={(event) => setOnly({ ...only, state: event.target.value })}
              options={[
                { value: "", label: e.allStates },
                ...(["pending", "reviewed", "approved"] as const).map((value) => ({ value, label: e.states[value] })),
              ]}
            />
            <Slider
              label={t.below}
              min={10}
              max={100}
              step={5}
              value={only.below}
              onChange={(below) => setOnly({ ...only, below })}
              format={(value) => (value >= 100 ? t.any : `${value}%`)}
            />
            <div>
              <Button disabled={JSON.stringify(only) === JSON.stringify(nothing)} onClick={() => setOnly(nothing)}>
                {e.clear}
              </Button>
            </div>
          </Panel>
        </div>
        <Panel
          title={
            shown.length
              ? fill(t.found, {
                  hits: words.count(hits(shown), t.hits),
                  passages: words.count(shown.length, t.passages),
                })
              : t.search
          }
          actions={
            shown.length > 0 && (
              <Button onClick={() => setOff(on.length ? new Set(shown.map(key)) : new Set())}>
                {on.length ? t.chooseNone : t.chooseAll}
              </Button>
            )
          }
        >
          <p role="status" className="quiet text-small">
            {said}
          </p>
          {shown.length ? (
            <div>
              {shown.slice(0, 300).map((one) => {
                const speaker = people?.find((item) => item.id === one.segment.speaker);
                return (
                  <FoundRow
                    key={key(one)}
                    start={one.segment.from}
                    speaker={speaker?.name.split(" ")[0] ?? ""}
                    tone={speaker?.tone}
                    pieces={one.pieces}
                    replacement={other || undefined}
                    checked={!one.segment.locked && !off.has(key(one))}
                    checkLabel={t.choose}
                    onCheck={(value) => {
                      const next = new Set(off);
                      if (value) next.delete(key(one));
                      else next.add(key(one));
                      setOff(next);
                    }}
                    place={
                      (where === "project" || one.segment.locked) && (
                        <span className="quiet text-small">
                          {[where === "project" && one.mediaName, one.segment.locked && t.lockedHint]
                            .filter(Boolean)
                            .join(". ")}
                        </span>
                      )
                    }
                    actions={
                      <>
                        {one.media === media && (
                          <IconButton
                            icon="play"
                            label={t.play}
                            onClick={() => sound.play(one.segment.from, one.segment.to)}
                          />
                        )}
                        <Button disabled={!other || one.segment.locked} onClick={() => replace([one])}>
                          {t.replaceOne}
                        </Button>
                      </>
                    }
                  />
                );
              })}
              <p className="quiet text-small">{t.note}</p>
            </div>
          ) : (
            <EmptyState title={asked.text.trim() ? fill(t.none, { text: asked.text.trim() }) : t.start}>
              <a href={hrefOf({ page: "media", media, step: "transcript" })}>{t.back}</a>
            </EmptyState>
          )}
        </Panel>
      </div>
      <Ready />
    </>
  );
}
