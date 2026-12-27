import {
  Button,
  Chip,
  DataTable,
  EmptyState,
  fill,
  formatTime,
  IconButton,
  KeyValues,
  PageHeader,
  Panel,
  Select,
  SpeakerName,
  TextField,
} from "@cuebrook/ui";
import { useMemo, useState, type PointerEvent } from "react";
import { Reading, Ready } from "../../App.tsx";
import { MergeSpeakers, NameSpeaker, SplitSpeaker } from "../../dialogs/SpeakerDialogs.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { Role, Segment, Speaker } from "../../lib/library.ts";
import { hrefOf } from "../../lib/router.ts";
import { useSound, type Sound } from "../../lib/sound.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";

const [SHORT, SHOWN] = [900, 60];

/** Passages where two people speak at the same time. */
const overlaps = (list: Segment[]) =>
  list.flatMap((one, at) => {
    const next = list[at + 1];
    return next && next.from < one.to && next.speaker !== one.speaker
      ? [{ id: `${one.id} ${next.id}`, from: next.from, to: Math.min(one.to, next.to), of: next }]
      : [];
  });

export function Speakers({ media }: { media: string }) {
  const text = useText();
  const t = text.speakers;
  const words = useWords();
  const { library, run } = useDesk();
  const file = useRead((library) => library.readMedia(media), `file ${media}`, "library").value;
  const people = useRead((library) => library.readSpeakers(media), `speakers ${media}`, "library");
  const main = useRead((library) => library.mainLayer(media), `main ${media}`, "library", "tasks").value;
  const view = useRead(
    async (library) => (main ? library.readLayer(main) : null),
    `layer ${main}`,
    "text",
    "library",
  ).value;
  const [dialog, setDialog] = useState<"add" | "merge" | "split" | null>(null);
  const sound = useSound(media);
  const segments = useMemo(() => view?.lines.flatMap((line) => line.segment ?? []) ?? [], [view]);
  if (!people.value || !file || main === undefined || view === undefined) return <Reading problem={people.problem} />;
  const speakers = people.value;
  if (!main || !segments.length) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{t.title}</h1>
        <EmptyState
          title={t.noText}
          actions={
            <Button variant="primary" href={hrefOf({ page: "transcribe" }, { media })}>
              {text.transcribe.title}
            </Button>
          }
        >
          {text.translation.noTextBody}
        </EmptyState>
        <Ready />
      </div>
    );
  }
  const assign = (ids: string[], speaker: string | null) =>
    run(() => library.changeText(main, { what: "speaker", ids, speaker }));
  const dialogs = (
    <>
      {dialog === "add" && (
        <NameSpeaker media={media} count={speakers.length} onMade={() => {}} onClose={() => setDialog(null)} />
      )}
      {dialog === "merge" && <MergeSpeakers media={media} speakers={speakers} onClose={() => setDialog(null)} />}
      {dialog === "split" && (
        <SplitSpeaker
          media={media}
          layer={main}
          speakers={speakers}
          segments={segments}
          onClose={() => setDialog(null)}
        />
      )}
    </>
  );
  if (!speakers.length) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{t.title}</h1>
        <EmptyState
          title={t.empty}
          actions={
            <Button variant="primary" icon="plus" onClick={() => setDialog("add")}>
              {t.add}
            </Button>
          }
        >
          {t.emptyBody}
        </EmptyState>
        {dialogs}
        <Ready />
      </div>
    );
  }
  const alone = segments.filter((one) => !one.speaker);
  const over = overlaps(segments);
  const doubts = [
    ...alone.map((of) => ({ of, why: "none" as const })),
    ...segments.filter((one) => one.speaker && one.to - one.from < SHORT).map((of) => ({ of, why: "short" as const })),
    ...over.map(({ of }) => ({ of, why: "over" as const })),
  ];
  const spoken = segments.filter((one) => one.speaker);
  const turns = spoken.filter((one, at) => at > 0 && spoken[at - 1].speaker !== one.speaker).length;
  return (
    <>
      <PageHeader
        title={t.title}
        description={fill(t.description, { people: words.count(speakers.length, t.people), name: file.name })}
        actions={
          <>
            <Button icon="plus" onClick={() => setDialog("add")}>
              {t.add}
            </Button>
            <Button icon="join" disabled={speakers.length < 2} onClick={() => setDialog("merge")}>
              {t.merge}
            </Button>
            <Button icon="cut" onClick={() => setDialog("split")}>
              {t.split}
            </Button>
          </>
        }
      />
      <div className="people">
        {speakers.map((one) => (
          <Person
            key={`${one.id} ${one.name}`}
            media={media}
            one={one}
            said={segments.filter((item) => item.speaker === one.id)}
            sound={sound}
            alone={
              alone.length > 0
                ? () =>
                    assign(
                      alone.map((item) => item.id),
                      one.id,
                    )
                : undefined
            }
          />
        ))}
      </div>
      <Panel title={t.when}>
        <Lanes
          speakers={speakers}
          segments={segments}
          sound={sound}
          over={over}
          onMove={(id, to) => assign([id], to)}
        />
        <div className="line">
          <span className="chips">
            <Chip tone="warning">{words.count(over.length, t.simultaneous)}</Chip>
            <Chip tone="info">{words.count(turns, t.turns)}</Chip>
          </span>
          <span className="quiet text-small">{t.whenHint}</span>
        </div>
      </Panel>
      <Panel title={t.check}>
        <DataTable
          caption={t.check}
          rows={doubts.slice(0, SHOWN)}
          rowKey={(row) => `${row.of.id} ${row.why}`}
          empty={t.nothingToCheck}
          minWidth={640}
          columns={[
            {
              id: "time",
              label: t.clock,
              width: 18,
              render: ({ of }) => (
                <span className="cb-row">
                  <IconButton icon="play" label={text.editor.play} onClick={() => sound.play(of.from, of.to)} />
                  {formatTime(of.from)}
                </span>
              ),
            },
            { id: "text", label: t.passage, width: 40, render: ({ of }) => of.text },
            {
              id: "who",
              label: t.assigned,
              width: 24,
              render: ({ of }) => (
                <Select
                  label={t.assigned}
                  hideLabel
                  value={of.speaker ?? ""}
                  onChange={(event) => void assign([of.id], event.target.value || null)}
                  options={[
                    { value: "", label: text.editor.noSpeaker },
                    ...speakers.map((one) => ({ value: one.id, label: one.name })),
                  ]}
                />
              ),
            },
            { id: "why", label: t.reason, width: 18, render: ({ why }) => t.reasons[why] },
          ]}
        />
        {doubts.length > SHOWN && <p className="quiet text-small">{fill(t.more, { count: SHOWN })}</p>}
      </Panel>
      {dialogs}
      <Ready />
    </>
  );
}

function Person(props: { media: string; one: Speaker; said: Segment[]; sound: Sound; alone?: () => void }) {
  const { media, one, said, sound, alone } = props;
  const text = useText();
  const t = text.speakers;
  const words = useWords();
  const { library, run } = useDesk();
  const [name, setName] = useState(one.name);
  const save = (part: Partial<Speaker>) => run(() => library.saveSpeaker(media, { ...one, ...part }));
  // The longest one says most about a voice.
  const best = said.reduce<Segment | null>(
    (found, item) => (!found || item.to - item.from > found.to - found.from ? item : found),
    null,
  );
  return (
    <Panel>
      <div className="person">
        <i style={{ background: `var(--speaker-${((one.tone - 1) % 6) + 1})` }} aria-hidden="true" />
        <TextField
          label={t.name}
          hideLabel
          value={name}
          maxLength={120}
          onChange={(event) => setName(event.target.value)}
          onBlur={() =>
            name.trim() ? name.trim() !== one.name && void save({ name: name.trim() }) : setName(one.name)
          }
          onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
        />
        <IconButton
          icon="play"
          label={fill(t.listen, { name: one.name })}
          disabled={!best}
          onClick={() => best && sound.play(best.from, best.to)}
        />
      </div>
      <div className="pair">
        <Select
          label={t.role}
          value={one.role}
          onChange={(event) => void save({ role: event.target.value as Role })}
          options={(Object.keys(t.roles) as Role[]).map((value) => ({ value, label: t.roles[value] }))}
        />
        <Select
          label={t.color}
          value={String(one.tone)}
          onChange={(event) => void save({ tone: Number(event.target.value) })}
          options={t.colors.map((label, at) => ({ value: String(at + 1), label }))}
        />
      </div>
      <KeyValues
        items={[
          { label: t.time, value: words.duration(said.reduce((sum, item) => sum + item.to - item.from, 0)) },
          { label: t.passages, value: words.number(said.length) },
        ]}
      />
      {alone && !said.length && <Button onClick={alone}>{t.all}</Button>}
    </Panel>
  );
}

/** One line for each person. A block goes to another line with the pointer; with the keyboard, the table below does the same. */
function Lanes(props: {
  speakers: Speaker[];
  segments: Segment[];
  sound: Sound;
  over: { id: string; from: number; to: number }[];
  onMove: (id: string, to: string) => void;
}) {
  const { speakers, segments, sound, over, onMove } = props;
  const t = useText().speakers;
  const [dragging, setDragging] = useState<{ id: string; over: string | null } | null>(null);
  const [first, last] = [segments[0].from, Math.max(...segments.map((one) => one.to))];
  const place = (from: number, to: number) => ({
    left: `${((from - first) / (last - first)) * 100}%`,
    width: `max(3px, ${((to - from) / (last - first)) * 100}%)`,
  });
  const laneAt = (event: PointerEvent) =>
    document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>("[data-lane]")?.dataset.lane ?? null;
  return (
    <div className="lanes">
      {speakers.map((one) => (
        <div key={one.id} data-lane={one.id} className={dragging?.over === one.id ? "is-over" : undefined}>
          <SpeakerName tone={one.tone}>{one.name}</SpeakerName>
          <div style={{ color: `var(--speaker-${((one.tone - 1) % 6) + 1})` }}>
            {segments
              .filter((item) => item.speaker === one.id)
              .map((item) => (
                <button
                  key={item.id}
                  type="button"
                  title={item.text}
                  aria-label={`${formatTime(item.from)}, ${item.text}`}
                  style={place(item.from, item.to)}
                  onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
                  onPointerMove={(event) => {
                    if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
                    const lane = laneAt(event);
                    if (dragging || lane !== one.id) setDragging({ id: item.id, over: lane });
                  }}
                  onPointerUp={(event) => {
                    const lane = laneAt(event);
                    if (dragging && lane && lane !== one.id) onMove(item.id, lane);
                    else if (!dragging) sound.play(item.from, item.to);
                    setDragging(null);
                  }}
                  onPointerCancel={() => setDragging(null)}
                  onKeyDown={(event) => event.key === "Enter" && sound.play(item.from, item.to)}
                />
              ))}
          </div>
        </div>
      ))}
      {over.length > 0 && (
        <div>
          <strong className="quiet">{t.together}</strong>
          <div className="lanes-over">
            {over.map((item) => (
              <i key={item.id} style={place(item.from, item.to)} />
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
