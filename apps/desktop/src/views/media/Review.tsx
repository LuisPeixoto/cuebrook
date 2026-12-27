import {
  Button,
  Checkbox,
  EmptyState,
  fill,
  formatTime,
  IconButton,
  PageHeader,
  Panel,
  Progress,
  Segmented,
  SuggestionRow,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { Fix, ReviewView, Suggestion, TextView, Verdict } from "../../lib/library.ts";
import { hrefOf } from "../../lib/router.ts";
import { useSound } from "../../lib/sound.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { MindSelect, useMinds, useSending } from "../Mind.tsx";

const fixes = [
  "grammar",
  "punctuation",
  "word",
  "name",
  "incomplete",
  "paragraph",
  "filler",
  "repetition",
] as const satisfies Fix[];
/** What takes a word away is only done when someone asks. */
const usual: Fix[] = ["grammar", "punctuation", "word", "name", "incomplete", "paragraph"];
/** A model is only needed for these. The rest is seen without one. */
const read: Fix[] = ["grammar", "punctuation", "word"];
const SHOWN = 200;

/** Changes that a model and some rules propose, accepted one by one. The text is only changed by a person. */
export function Review({ media, query }: { media: string; query: URLSearchParams }) {
  const text = useText();
  const { value, problem } = useRead(
    async (library) => {
      const layer = query.get("layer") ?? (await library.mainLayer(media));
      return layer ? { view: await library.readLayer(layer), review: await library.readReview(layer) } : null;
    },
    `review ${media} ${query.get("layer")}`,
    "text",
    "library",
  );
  if (value === undefined) return <Reading problem={problem} />;
  if (!value)
    return (
      <div className="alone">
        <h1 className="cb-hidden">{text.review.title}</h1>
        <EmptyState
          title={text.review.noText}
          actions={
            <Button variant="primary" href={hrefOf({ page: "transcribe" }, { media })}>
              {text.transcribe.title}
            </Button>
          }
        />
        <Ready />
      </div>
    );
  return (
    <Desk key={value.view.layer.id} media={media} view={value.view} review={value.review} start={query.get("view")} />
  );
}

function Desk(props: { media: string; view: TextView; review: ReviewView; start: string | null }) {
  const { media, view, review, start } = props;
  const text = useText();
  const t = text.review;
  const words = useWords();
  const { library, run, live } = useDesk();
  const layer = view.layer.id;
  const [asked, setAsked] = useState<Fix[]>(review.asked?.fixes ?? usual);
  const [shown, setShown] = useState(start === "now" || start === "before" ? start : "changes");
  const [chosen, setChosen] = useState<string | null>(null);
  const [gone, setGone] = useState(false);
  const minds = useMinds(review.asked?.mind);
  const sending = useSending();
  const sound = useSound(media);
  const tasks = useRead((library) => library.readTasks(), "tasks", "tasks").value;
  const task = tasks?.find(
    (one) => one.kind === "review" && one.layer === layer && ["waiting", "running"].includes(one.state),
  );
  const going = task && live.tasks[task.id];
  const list = review.suggestions;
  const open = list.filter((one) => one.verdict === "open");
  const count = (verdict: Verdict) => list.filter((one) => one.verdict === verdict).length;
  const at = Math.max(
    0,
    list.findIndex((one) => one.id === chosen),
  );
  const needs = read.some((fix) => asked.includes(fix));
  const letters = view.lines.reduce((sum, line) => sum + (line.segment?.text.length ?? 0), 0);
  const judge = (ids: string[], verdict: Verdict) =>
    run(async () => setGone((await library.judgeSuggestions(layer, ids, verdict)) > 0));
  const begin = () =>
    sending.ask([needs ? minds.service : undefined], letters, () => {
      void run(() => library.reviewText(layer, { fixes: asked, mind: needs ? minds.mind : null }));
    });
  const pick = (one: Suggestion | undefined) => {
    if (!one) return;
    setChosen(one.id);
    document.getElementById(one.id)?.scrollIntoView({ block: "center" });
  };
  const writing = open.filter((one) => one.fix === "grammar" || one.fix === "punctuation");
  const reason = (one: Suggestion) =>
    fill(t.reasons[one.fix], {
      detail: one.fix === "paragraph" ? words.number(Number(one.detail) / 1000, 1) : one.detail,
    });
  return (
    <>
      <PageHeader
        title={t.title}
        description={fill(t.description, { count: words.count(open.length, t.counts) })}
        actions={
          <>
            <Segmented
              label={t.view}
              value={shown}
              onChange={setShown}
              options={(["before", "now", "changes"] as const).map((value) => ({ value, label: t.views[value] }))}
            />
            <Button
              disabled={!open.length || !!task}
              onClick={() =>
                judge(
                  open.map((one) => one.id),
                  "rejected",
                )
              }
            >
              {t.rejectAll}
            </Button>
            <Button
              variant="primary"
              disabled={!writing.length || !!task}
              onClick={() =>
                judge(
                  writing.map((one) => one.id),
                  "accepted",
                )
              }
            >
              {t.acceptWriting}
            </Button>
          </>
        }
      />
      <div className="with-side side-first small-side">
        <div className="stack">
          <Panel title={t.what}>
            {fixes.map((fix) => (
              <Checkbox
                key={fix}
                label={t.fixes[fix]}
                hint={fix === "filler" ? t.fillerHint : undefined}
                checked={asked.includes(fix)}
                onChange={(on) => setAsked(on ? [...asked, fix] : asked.filter((one) => one !== fix))}
              />
            ))}
            <Button icon="spark" full disabled={!asked.length || !!task || (needs && !minds.mind)} onClick={begin}>
              {review.asked ? t.again : t.start}
            </Button>
          </Panel>
          {needs && (
            <Panel title={text.mind.label}>
              <MindSelect minds={minds} hideLabel />
              {minds.options.length > 0 && <p className="quiet text-small">{text.mind.hint}</p>}
            </Panel>
          )}
          <Panel title={t.limit}>
            <p>{t.limitBody}</p>
          </Panel>
        </div>
        <div className="stack">
          {task && (
            <Panel>
              <Progress label={t.reading} hint={t.readingHint} value={going ? (going.done / going.total) * 100 : 0} />
            </Panel>
          )}
          {shown === "changes" ? (
            <Panel
              title={t.suggestions}
              actions={
                list.length > 0 && (
                  <span className="cb-row">
                    <span className="quiet text-small" role="status">
                      {gone
                        ? t.changed
                        : fill(t.judged, {
                            accepted: words.count(count("accepted"), t.accepted),
                            rejected: words.count(count("rejected"), t.rejected),
                          })}
                    </span>
                    <IconButton icon="up" label={t.previous} disabled={at === 0} onClick={() => pick(list[at - 1])} />
                    <IconButton
                      icon="down"
                      label={t.next}
                      disabled={at >= Math.min(list.length, SHOWN) - 1}
                      onClick={() => pick(list[at + 1])}
                    />
                  </span>
                )
              }
            >
              {!list.length && <EmptyState title={review.asked ? t.clean : t.none}>{t.noneBody}</EmptyState>}
              <div>
                {list.slice(0, SHOWN).map((one, index) => (
                  <div key={one.id} id={one.id}>
                    <SuggestionRow
                      start={one.from}
                      kind={t.kinds[one.fix]}
                      language={view.layer.language}
                      selected={index === at}
                      onSelect={() => setChosen(one.id)}
                      parts={one.fix === "paragraph" ? [{ text: "", after: "¶ " }, ...one.parts] : one.parts}
                      reason={reason(one)}
                      actions={
                        <>
                          <IconButton icon="play" label={t.listen} onClick={() => sound.play(one.from, one.to)} />
                          {one.verdict === "open" ? (
                            <>
                              <Button disabled={!!task} onClick={() => judge([one.id], "rejected")}>
                                {t.reject}
                              </Button>
                              <Button variant="strong" disabled={!!task} onClick={() => judge([one.id], "accepted")}>
                                {t.accept}
                              </Button>
                            </>
                          ) : (
                            <>
                              <span className="quiet">
                                {words.count(1, one.verdict === "accepted" ? t.accepted : t.rejected)}
                              </span>
                              <Button disabled={!!task} onClick={() => judge([one.id], "open")}>
                                {t.undo}
                              </Button>
                            </>
                          )}
                        </>
                      }
                    />
                  </div>
                ))}
              </div>
              {list.length > SHOWN && <p className="quiet text-small">{fill(text.speakers.more, { count: SHOWN })}</p>}
            </Panel>
          ) : (
            <Whole view={view} before={shown === "before" ? review.before : undefined} />
          )}
        </div>
      </div>
      {sending.dialog}
      <Ready />
    </>
  );
}

/** The text to be read, with its paragraphs. */
function Whole({ view, before }: { view: TextView; before?: Record<string, string> }) {
  const t = useText().review;
  const groups: { id: string; from: number; text: string; speaker: string | null }[] = [];
  for (const { segment } of view.lines) {
    if (!segment?.text.trim()) continue;
    const said = before?.[segment.id] ?? segment.text;
    const last = groups.at(-1);
    if (last && last.speaker === segment.speaker && (before || !segment.paragraph)) last.text += ` ${said}`;
    else groups.push({ id: segment.id, from: segment.from, text: said, speaker: segment.speaker });
  }
  return (
    <Panel title={before ? t.views.before : t.views.now}>
      <div className="reading">
        {groups.map((one) => (
          <div key={one.id}>
            <time className="quiet text-small">{formatTime(one.from)}</time>
            <p className="text-transcript" lang={view.layer.language} dir="auto">
              {one.text}
            </p>
          </div>
        ))}
      </div>
    </Panel>
  );
}
