import {
  Button,
  Checkbox,
  EmptyState,
  fill,
  FoundRow,
  IconButton,
  PageHeader,
  Panel,
  Picture,
  Select,
  TextField,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Match } from "../lib/library.ts";
import { go, hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

const nothing = { project: "", speaker: "", language: "", kind: "", reviewed: false };
export const momentHref = (one: Match) =>
  hrefOf(
    { page: "media", media: one.media, step: one.kind === "translation" ? "translation" : "transcript" },
    { layer: one.layer, at: String(one.segment.from) },
  );

/** A word in everything that was ever transcribed, opened at the moment it was said. */
export function LibraryPage({ query }: { query: URLSearchParams }) {
  const asked = query.get("q")?.trim() ?? "";
  return <Search key={asked} asked={asked} />;
}

function Search({ asked }: { asked: string }) {
  const text = useText();
  const t = text.library;
  const words = useWords();
  const { library, run } = useDesk();
  const [typed, setTyped] = useState(asked);
  const [only, setOnly] = useState(nothing);
  const [order, setOrder] = useState("best");
  const whole = useRead((library) => library.read(), "library");
  const found = useRead(
    async (library) =>
      asked ? library.findText({ in: "everything" }, { text: asked, case: false, whole: false, similar: false }) : [],
    `search ${asked}`,
    "text",
    "library",
  );
  const files = [...new Set(found.value?.map((one) => one.media))];
  const people = useRead(
    async (library) => (await Promise.all(files.map((one) => library.readSpeakers(one)))).flat(),
    `people ${files.join()}`,
    "library",
  ).value;
  if (!whole.value || !found.value) return <Reading problem={whole.problem ?? found.problem} />;
  const all = found.value;
  const { projects } = whole.value;
  const nameOf = (id: string | null) => people?.find((one) => one.id === id)?.name;
  const shown = all.filter(
    (one) =>
      (!only.project || one.project === only.project) &&
      (!only.speaker || nameOf(one.segment.speaker) === only.speaker) &&
      (!only.language || one.language === only.language) &&
      (!only.kind || one.kind === only.kind) &&
      (!only.reviewed || one.segment.reviewed),
  );
  if (order === "project") {
    shown.sort(
      (a, b) =>
        a.projectName.localeCompare(b.projectName) ||
        a.mediaName.localeCompare(b.mediaName) ||
        a.segment.from - b.segment.from,
    );
  }
  const choice = (key: "project" | "speaker" | "language" | "kind", options: { value: string; label: string }[]) => (
    <Select
      label={t[key]}
      value={only[key]}
      onChange={(event) => setOnly({ ...only, [key]: event.target.value })}
      options={[{ value: "", label: t.all }, ...options]}
    />
  );
  const unique = <T extends string>(list: T[]) => [...new Set(list)].sort();
  return (
    <>
      <PageHeader
        title={t.title}
        description={fill(t.description, {
          duration: words.duration(projects.reduce((sum, one) => sum + one.duration, 0)),
          files: words.count(
            projects.reduce((sum, one) => sum + one.media, 0),
            t.files,
          ),
          projects: words.count(projects.length, text.counts.projects),
        })}
      />
      <form
        className="search-line"
        onSubmit={(event) => {
          event.preventDefault();
          go({ page: "library" }, typed.trim() ? { q: typed.trim() } : {});
        }}
      >
        <TextField
          label={t.search}
          hideLabel
          placeholder={t.search}
          autoFocus
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
        />
        <Button type="submit" variant="primary" icon="search">
          {t.go}
        </Button>
      </form>
      {!asked ? (
        <div className="alone">
          <EmptyState title={t.start}>{t.startBody}</EmptyState>
        </div>
      ) : (
        <div className="with-side side-first small-side">
          <Panel title={t.filter}>
            {choice(
              "project",
              unique(all.map((one) => one.project)).map((id) => ({
                value: id,
                label: all.find((one) => one.project === id)!.projectName,
              })),
            )}
            {choice(
              "speaker",
              unique(all.flatMap((one) => nameOf(one.segment.speaker) ?? [])).map((name) => ({
                value: name,
                label: name,
              })),
            )}
            {choice(
              "language",
              unique(all.map((one) => one.language)).map((code) => ({ value: code, label: words.language(code) })),
            )}
            {choice(
              "kind",
              unique(all.map((one) => one.kind)).map((kind) => ({ value: kind, label: t.kinds[kind] })),
            )}
            <Checkbox
              label={t.onlyReviewed}
              checked={only.reviewed}
              onChange={(reviewed) => setOnly({ ...only, reviewed })}
            />
          </Panel>
          <Panel
            title={
              shown.length
                ? fill(t.found, {
                    moments: words.count(shown.length, t.moments),
                    files: words.count(new Set(shown.map((one) => one.media)).size, t.files),
                  })
                : fill(t.none, { text: asked })
            }
            actions={
              shown.length > 0 && (
                <Select
                  label={t.order}
                  hideLabel
                  value={order}
                  onChange={(event) => setOrder(event.target.value)}
                  options={(["best", "project"] as const).map((value) => ({ value, label: t.orders[value] }))}
                />
              )
            }
          >
            {shown.length ? (
              <div>
                {shown.map((one) => (
                  <div key={`${one.layer} ${one.segment.id}`} className="moment">
                    <MomentPicture media={one.media} />
                    <FoundRow
                      start={one.segment.from}
                      pieces={one.pieces}
                      place={
                        <span className="cb-row text-small">
                          <a href={momentHref(one)}>{one.mediaName}</a>
                          <span className="quiet">{one.projectName}</span>
                          <span className="quiet">{words.language(one.language)}</span>
                        </span>
                      }
                      actions={
                        <IconButton
                          icon="play"
                          label={t.listen}
                          onClick={() =>
                            run(() =>
                              library.playSound(one.media, one.segment.from, one.segment.to, 1, { of: "original" }),
                            )
                          }
                        />
                      }
                    />
                  </div>
                ))}
                {all.length >= 200 && <p className="quiet text-small">{t.many}</p>}
              </div>
            ) : (
              <p className="quiet">{t.noneBody}</p>
            )}
          </Panel>
        </div>
      )}
      <Ready />
    </>
  );
}

function MomentPicture({ media }: { media: string }) {
  const src = useRead((library) => library.readPicture(media), `picture ${media}`).value;
  return <Picture src={src} icon="wave" />;
}
