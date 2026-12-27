import {
  Button,
  Chip,
  fill,
  formatTime,
  KeyValues,
  Panel,
  Segmented,
  Select,
  TextArea,
  TextField,
  Toggle,
} from "@cuebrook/ui";
import { useCallback, useState } from "react";
import { NameSpeaker } from "../../dialogs/SpeakerDialogs.tsx";
import { useEar } from "../../dialogs/Rehear.tsx";
import { useKeyNames, useSettings } from "../../lib/desk-settings.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { Change, LayerView, Speaker, TextLine, TextView } from "../../lib/library.ts";
import { hrefOf } from "../../lib/router.ts";
import { useSpot, type Sound, type Spot } from "../../lib/sound.ts";
import { parseTime } from "../../lib/time.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { MindSelect, useMinds, useSending } from "../Mind.tsx";
import { baseOf, stateOf } from "./TextEditor.tsx";

/** What is known about the chosen passage, and what can be done with it. */
export function Side(props: {
  line: TextLine;
  number: number;
  view: TextView;
  layer: LayerView;
  sound: Sound;
  speakers: Speaker[];
  /** Another language than the one of the text. */ language?: string;
  busy: boolean;
  onWrite: () => void;
  onChange: (change: Change) => Promise<unknown>;
  onState: (state: "pending" | "reviewed" | "approved") => Promise<unknown>;
  onNext: () => void;
  onSpeaker: (id: string | null) => void;
}) {
  const { line, number, view, layer, sound, speakers, language, onWrite, onChange, onState, onSpeaker } = props;
  const text = useText();
  const t = text.translation;
  const e = text.editor;
  const words = useWords();
  const keyNames = useKeyNames();
  const { library, run } = useDesk();
  const { settings, change: choose } = useSettings();
  const [note, setNote] = useState(line.segment?.note ?? "");
  const [naming, setNaming] = useState(false);
  const ear = useEar();
  const { segment, source } = line;
  const base = baseOf(line);
  const isTranslation = view.source !== null;
  const again = () =>
    run(async () => {
      await library.translateAgain(layer.id, source ? [source.id] : []);
    });
  const busy = layer.state === "running" || layer.state === "waiting";
  const state = stateOf(line);
  const sure = base.words.length
    ? base.words.reduce((sum, word) => sum + word.confidence, 0) / base.words.length
    : undefined;
  return (
    <div className="stack">
      {line.outdated && segment && (
        <Panel title={source ? t.changed : t.orphan} urgent>
          <p className="text-small">{source ? t.changedBody : t.orphanBody}</p>
          {source && segment.sourceText && (
            <p className="quiet text-small" lang={view.source?.language}>
              {fill(t.before, { text: segment.sourceText })}
            </p>
          )}
          <div className="cb-row">
            {source ? (
              <>
                <Button onClick={() => onChange({ what: "keep", ids: [segment.id] })}>{t.keep}</Button>
                <Button variant="strong" disabled={busy || segment.locked} onClick={again}>
                  {t.again}
                </Button>
              </>
            ) : (
              <Button variant="danger" onClick={() => onChange({ what: "remove", ids: [segment.id] })}>
                {t.remove}
              </Button>
            )}
          </div>
        </Panel>
      )}
      <Panel title={fill(e.passage, { number: words.number(number) })}>
        {!isTranslation && segment && (
          <>
            <Times
              key={`${segment.from} ${segment.to}`}
              from={segment.from}
              to={segment.to}
              disabled={segment.locked}
              onSave={(from, to) => onChange({ what: "time", id: segment.id, from, to })}
            />
            <Select
              label={e.speaker}
              value={segment.speaker ?? ""}
              disabled={segment.locked}
              onChange={(event) => {
                if (event.target.value === "new") setNaming(true);
                else onSpeaker(event.target.value || null);
              }}
              options={[
                { value: "", label: e.noSpeaker },
                ...speakers.map((one) => ({ value: one.id, label: one.name })),
                { value: "new", label: e.newSpeaker },
              ]}
            />
          </>
        )}
        {segment ? (
          <Segmented
            label={e.state}
            showLabel
            value={state === "outdated" ? "pending" : state}
            onChange={(value) => void onState(value as "pending")}
            options={(["pending", "reviewed", "approved"] as const).map((value) => ({ value, label: e.states[value] }))}
          />
        ) : (
          <p className="quiet text-small">{t.missing}</p>
        )}
        {segment?.locked && <p className="quiet text-small">{isTranslation ? t.lockedHint : e.lockedHint}</p>}
        {!isTranslation && (
          <KeyValues
            items={[
              ...(sure === undefined ? [] : [{ label: e.average, value: `${words.number(sure * 100)}%` }]),
              ...(base.words.length ? [{ label: e.word, value: <WordNow sound={sound} line={line} /> }] : []),
              { label: e.language, value: words.language(language ?? view.layer.language) },
            ]}
          />
        )}
        <div className="cb-row">
          <Button icon="play" onClick={() => sound.play(base.from, base.to)}>
            {e.play}
          </Button>
          <Button icon="edit" disabled={segment?.locked} onClick={onWrite}>
            {t.write}
          </Button>
          {!isTranslation && segment && (
            <Button
              disabled={segment.locked || props.busy || !ear.model}
              title={ear.model ? undefined : e.noModel}
              onClick={() => run(() => library.alignWords(layer.id, [segment.id], ear.options(view.layer.language)))}
            >
              {e.align}
            </Button>
          )}
          {isTranslation && !line.outdated && (
            <Button icon="spark" disabled={busy || segment?.locked} onClick={again}>
              {segment ? t.again : t.translate}
            </Button>
          )}
        </div>
      </Panel>
      {line.terms.length > 0 && (
        <Panel title={t.terms} actions={<a href={hrefOf({ page: "glossaries" })}>{t.open}</a>}>
          <p className="quiet text-small">{t.termsHint}</p>
          <div className="chips">
            {line.terms.map((term) => (
              <Chip key={term.from} tone="warning">{`${term.from}: ${term.to}`}</Chip>
            ))}
          </div>
        </Panel>
      )}
      {isTranslation && source && <Idioms layer={layer} source={source.id} language={view.layer.language} />}
      {segment && (
        <Panel title={t.note}>
          <TextArea
            label={t.note}
            hideLabel
            rows={2}
            value={note}
            onChange={(event) => setNote(event.target.value)}
            onBlur={() => note !== segment.note && void onChange({ what: "note", id: segment.id, note })}
          />
        </Panel>
      )}
      <Panel
        title={e.keyboard}
        actions={<a href={hrefOf({ page: "settings", section: "shortcuts" })}>{e.shortcuts}</a>}
      >
        <KeyValues
          items={(["playPause", "next", "approve", ...(isTranslation ? [] : (["split"] as const))] as const).map(
            (action) => ({ label: text.shortcuts.actions[action], value: keyNames(action) }),
          )}
        />
        <Toggle
          label={e.autoplay}
          checked={settings.autoplay === "yes"}
          onChange={(on) => choose({ autoplay: on ? "yes" : "no" })}
        />
        <p className="quiet text-small">{t.keys}</p>
      </Panel>
      {naming && (
        <NameSpeaker
          media={view.layer.media}
          count={speakers.length}
          onMade={(id) => onSpeaker(id)}
          onClose={() => setNaming(false)}
        />
      )}
    </div>
  );
}

/** Groups of words of the original that cannot be translated word by word. */
function Idioms({ layer, source, language }: { layer: LayerView; source: string; language: string }) {
  const text = useText();
  const t = text.translation;
  const { library, run } = useDesk();
  const minds = useMinds();
  const sending = useSending();
  const idioms = useRead((library) => library.readIdioms(layer.id), `idioms ${layer.id}`, "text", "library").value;
  const task = useRead((library) => library.readTasks(), "tasks", "tasks").value?.find(
    (one) => one.kind === "study" && one.layer === layer.id && ["waiting", "running"].includes(one.state),
  );
  const here = idioms?.filter((one) => one.segment === source) ?? [];
  if (idioms === undefined || (idioms && !here.length)) return null;
  const letters = layer.segments * 80;
  return (
    <Panel title={t.idioms}>
      {here.map((one) => (
        <div key={one.said} className="stack-tight">
          <strong>“{one.said}”</strong>
          <KeyValues
            items={[
              { label: t.literal, value: one.literal },
              { label: t.meaning, value: one.meaning },
            ]}
          />
        </div>
      ))}
      {!idioms && (
        <>
          <MindSelect minds={minds} />
          <Button
            icon="spark"
            disabled={!minds.mind || !!task}
            onClick={() =>
              sending.ask([minds.service], letters, () => {
                void run(() => library.studyText(layer.id, { parts: ["idioms"], mind: minds.mind!, language }));
              })
            }
          >
            {task ? text.task.reading : t.findIdioms}
          </Button>
          {sending.dialog}
        </>
      )}
    </Panel>
  );
}

function WordNow({ sound, line }: { sound: Sound; line: TextLine }) {
  const { wordValue } = useText().editor;
  const words = useWords();
  const base = baseOf(line);
  const at = useSpot(
    sound,
    useCallback((spot: Spot) => base.words.reduce((found, word, i) => (word.from <= spot.at ? i : found), 0), [base]),
  );
  const word = base.words[at];
  return <>{fill(wordValue, { word: word.text.trim(), percent: words.number(word.confidence * 100) })}</>;
}

function Times(props: { from: number; to: number; disabled: boolean; onSave: (from: number, to: number) => void }) {
  const { from, to, disabled, onSave } = props;
  const e = useText().editor;
  const [start, setStart] = useState(() => formatTime(from, true));
  const [end, setEnd] = useState(() => formatTime(to, true));
  const [a, b] = [parseTime(start), parseTime(end)];
  const wrong = a === null || b === null || a >= b;
  const save = () => {
    if (!wrong && (a !== from || b !== to)) onSave(a, b);
  };
  const field = (label: string, value: string, set: (value: string) => void) => (
    <TextField
      label={label}
      value={value}
      disabled={disabled}
      inputMode="numeric"
      onChange={(event) => set(event.target.value)}
      onBlur={save}
      onKeyDown={(event) => event.key === "Enter" && save()}
    />
  );
  return (
    <>
      <div className="pair">
        {field(e.start, start, setStart)}
        {field(e.end, end, setEnd)}
      </div>
      {wrong && (
        <p role="alert" className="text-small">
          {e.badTime}
        </p>
      )}
    </>
  );
}
