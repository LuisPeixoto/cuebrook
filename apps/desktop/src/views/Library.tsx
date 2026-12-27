import {
  Button,
  Checkbox,
  Chip,
  EmptyState,
  fill,
  FoundRow,
  IconButton,
  KeyValues,
  PageHeader,
  Panel,
  Picture,
  Segmented,
  Select,
  TextField,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { LayerView, Match, NearView } from "../lib/library.ts";
import { go, hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";
import { MissingModel } from "./Mind.tsx";

const nothing = { project: "", speaker: "", language: "", kind: "", reviewed: false };
export const momentHref = (one: Match) =>
  hrefOf(
    { page: "media", media: one.media, step: one.kind === "translation" ? "translation" : "transcript" },
    { layer: one.layer, at: String(one.segment.from) },
  );

/** A word in everything that was ever transcribed, opened at the moment it was said. */
export function LibraryPage({ query }: { query: URLSearchParams }) {
  const asked = query.get("q")?.trim() ?? "";
  const meaning = query.get("by") === "meaning";
  return <Search key={`${meaning} ${asked}`} asked={asked} meaning={meaning} />;
}

/** A moment that was found, by its words or by its meaning. */
interface Moment {
  key: string;
  href: string;
  media: string;
  mediaName: string;
  project: string;
  projectName: string;
  language: string;
  kind: LayerView["kind"];
  speaker: string | null;
  reviewed: boolean;
  from: number;
  to: number;
  pieces: { text: string; hit: boolean }[];
  near?: NearView["near"];
}
const byWords = (one: Match): Moment => ({
  key: `${one.layer} ${one.segment.id}`,
  href: momentHref(one),
  media: one.media,
  mediaName: one.mediaName,
  project: one.project,
  projectName: one.projectName,
  language: one.language,
  kind: one.kind,
  speaker: one.segment.speaker,
  reviewed: one.segment.reviewed,
  from: one.segment.from,
  to: one.segment.to,
  pieces: one.pieces,
});
const byMeaning = (one: NearView): Moment => ({
  key: `${one.layer} ${one.segment}`,
  href: hrefOf({ page: "media", media: one.media, step: "transcript" }, { layer: one.layer, at: String(one.from) }),
  media: one.media,
  mediaName: one.mediaName,
  project: one.project,
  projectName: one.projectName,
  language: one.language,
  kind: "transcript",
  speaker: one.speaker,
  reviewed: one.reviewed,
  from: one.from,
  to: one.to,
  pieces: [{ text: one.text, hit: false }],
  near: one.near,
});

function Search({ asked, meaning }: { asked: string; meaning: boolean }) {
  const text = useText();
  const t = text.library;
  const words = useWords();
  const { library, run } = useDesk();
  const [typed, setTyped] = useState(asked);
  const [only, setOnly] = useState(nothing);
  const [order, setOrder] = useState("best");
  const whole = useRead((library) => library.read(), "library");
  const models = useRead((library) => library.readModels(), "models", "models").value;
  const sense = models?.models.some((one) => one.kind === "meaning" && one.state === "installed");
  const found = useRead(
    async (library): Promise<Moment[]> => {
      if (!asked || (meaning && !sense)) return [];
      if (meaning) return (await library.findMeaning(asked)).map(byMeaning);
      const words = { text: asked, case: false, whole: false, similar: false };
      return (await library.findText({ in: "everything" }, words)).map(byWords);
    },
    `search ${meaning} ${sense} ${asked}`,
    ...(meaning ? [] : (["text", "library"] as const)),
  );
  const saved = useRead((library) => library.readSearches(), "searches", "library").value ?? [];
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
      (!only.speaker || nameOf(one.speaker) === only.speaker) &&
      (!only.language || one.language === only.language) &&
      (!only.kind || one.kind === only.kind) &&
      (!only.reviewed || one.reviewed),
  );
  if (order === "project") {
    shown.sort(
      (a, b) => a.projectName.localeCompare(b.projectName) || a.mediaName.localeCompare(b.mediaName) || a.from - b.from,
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
  const search = (words: string, near: boolean) =>
    go({ page: "library" }, { ...(words.trim() ? { q: words.trim() } : {}), ...(near ? { by: "meaning" } : {}) });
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
          search(typed, meaning);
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
        <Segmented
          label={t.how}
          value={meaning ? "meaning" : "words"}
          onChange={(value) => search(typed, value === "meaning")}
          options={(["words", "meaning"] as const).map((value) => ({ value, label: t.hows[value] }))}
        />
        <Button type="submit" variant="primary" icon="search">
          {t.go}
        </Button>
      </form>
      {meaning && <MissingModel kind="meaning" title={t.senseMissing} />}
      {!asked || (meaning && !sense) ? (
        <div className="with-side">
          <EmptyState title={t.start}>{t.startBody}</EmptyState>
          <Shelf saved={saved} meaning={meaning} onSearch={search} />
        </div>
      ) : (
        <div className="library-page">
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
              unique(all.flatMap((one) => nameOf(one.speaker) ?? [])).map((name) => ({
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
                : fill(meaning ? t.noMeaning : t.none, { text: asked })
            }
            actions={
              <span className="cb-row">
                {!saved.includes(asked) && (
                  <Button variant="quiet" onClick={() => run(() => library.saveSearch(asked))}>
                    {t.save}
                  </Button>
                )}
                {shown.length > 0 && (
                  <Select
                    label={t.order}
                    hideLabel
                    value={order}
                    onChange={(event) => setOrder(event.target.value)}
                    options={(["best", "project"] as const).map((value) => ({ value, label: t.orders[value] }))}
                  />
                )}
              </span>
            }
          >
            {shown.length ? (
              <div>
                {shown.map((one) => (
                  <div key={one.key} className="moment">
                    <MomentPicture media={one.media} />
                    <FoundRow
                      start={one.from}
                      pieces={one.pieces}
                      place={
                        <span className="cb-row text-small">
                          <a href={one.href}>{one.mediaName}</a>
                          <span className="quiet">{one.projectName}</span>
                          <span className="quiet">{words.language(one.language)}</span>
                          {one.near && (
                            <Chip tone={one.near === "very" ? "positive" : "neutral"}>{t.nears[one.near]}</Chip>
                          )}
                        </span>
                      }
                      actions={
                        <IconButton
                          icon="play"
                          label={t.listen}
                          onClick={() =>
                            run(() => library.playSound(one.media, one.from, one.to, 1, { of: "original" }))
                          }
                        />
                      }
                    />
                  </div>
                ))}
                {!meaning && all.length >= 200 && <p className="quiet text-small">{t.many}</p>}
              </div>
            ) : (
              <p className="quiet">{meaning ? t.noMeaningBody : t.noneBody}</p>
            )}
          </Panel>
          <Shelf saved={saved} meaning={meaning} onSearch={search} />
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

/** What the library speaks of, the searches that were kept, and the state of the index. */
function Shelf(props: { saved: string[]; meaning: boolean; onSearch: (words: string, meaning: boolean) => void }) {
  const { saved, meaning, onSearch } = props;
  const text = useText();
  const t = text.library;
  const words = useWords();
  const { library, run } = useDesk();
  const themes = useRead((library) => library.readThemes(), "themes", "text", "library").value ?? [];
  const index = useRead((library) => library.readIndex(), "index", "text", "library", "tasks").value;
  const tasks = useRead((library) => library.readTasks(), "tasks", "tasks").value;
  const working = tasks?.some((one) => one.kind === "index" && ["waiting", "running"].includes(one.state));
  const fresh = !!index && index.ready === index.texts;
  return (
    <div className="stack">
      {themes.length > 0 && (
        <Panel title={t.themes}>
          {themes.map(([word, length]) => (
            <div key={word} className="line">
              <button type="button" className="as-link" onClick={() => onSearch(word, meaning)}>
                {word}
              </button>
              <span className="quiet">{words.duration(length)}</span>
            </div>
          ))}
        </Panel>
      )}
      <Panel title={t.saved}>
        {!saved.length && <p className="quiet">{t.noSaved}</p>}
        {saved.map((one) => (
          <div key={one} className="line">
            <button type="button" className="as-link" onClick={() => onSearch(one, meaning)}>
              {one}
            </button>
            <IconButton
              icon="close"
              label={fill(t.forget, { text: one })}
              onClick={() => run(() => library.removeSearch(one))}
            />
          </div>
        ))}
      </Panel>
      {index && index.texts > 0 && (
        <Panel title={t.index}>
          <KeyValues
            items={[
              { label: t.indexState, value: working ? t.updating : fresh ? t.upToDate : t.toUpdate },
              {
                label: t.index,
                value: fill(t.indexed, { ready: words.number(index.ready), texts: words.number(index.texts) }),
              },
              { label: t.size, value: words.size(index.bytes) },
            ]}
          />
          {!fresh && (
            <Button full disabled={working} onClick={() => run(() => library.updateIndex())}>
              {t.update}
            </Button>
          )}
          <p className="quiet text-small">{t.local}</p>
        </Panel>
      )}
    </div>
  );
}
