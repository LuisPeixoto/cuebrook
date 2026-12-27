import { Button, Checkbox, Dialog, fill, formatTime, Select, TextField } from "@cuebrook/ui";
import { useState } from "react";
import { useText } from "../lib/i18n/index.tsx";
import type { Segment, Speaker } from "../lib/library.ts";
import { useDesk } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

export function NameSpeaker(props: {
  media: string;
  /** How many there are, to suggest a name. */ count: number;
  onMade: (id: string) => void;
  onClose: () => void;
}) {
  const { media, count, onMade, onClose } = props;
  const text = useText();
  const { library, run } = useDesk();
  const [name, setName] = useState("");
  const save = async () => {
    const id = await run(() =>
      library.newSpeaker(media, name.trim() || fill(text.speakers.newName, { number: count + 1 })),
    );
    if (id) onMade(id);
    onClose();
  };
  return (
    <Dialog
      open
      onClose={onClose}
      title={text.speakers.add}
      actions={
        <>
          <Button onClick={onClose}>{text.common.cancel}</Button>
          <Button variant="primary" onClick={save}>
            {text.common.create}
          </Button>
        </>
      }
    >
      <TextField
        label={text.editor.speakerName}
        autoFocus
        value={name}
        placeholder={fill(text.speakers.newName, { number: count + 1 })}
        onChange={(event) => setName(event.target.value)}
        onKeyDown={(event) => event.key === "Enter" && !event.nativeEvent.isComposing && void save()}
      />
    </Dialog>
  );
}

export function MergeSpeakers({
  media,
  speakers,
  onClose,
}: {
  media: string;
  speakers: Speaker[];
  onClose: () => void;
}) {
  const text = useText();
  const t = text.speakers;
  const { library, run } = useDesk();
  const [from, setFrom] = useState(speakers[1].id);
  const [into, setInto] = useState(speakers[0].id);
  const options = speakers.map((one) => ({ value: one.id, label: one.name }));
  return (
    <Dialog
      open
      onClose={onClose}
      title={t.merge}
      actions={
        <>
          <Button onClick={onClose}>{text.common.cancel}</Button>
          <Button
            variant="primary"
            icon="join"
            disabled={from === into}
            onClick={async () => {
              await run(() => library.mergeSpeakers(media, from, into));
              onClose();
            }}
          >
            {t.mergeAction}
          </Button>
        </>
      }
    >
      <p>{t.mergeBody}</p>
      <div className="pair">
        <Select label={t.from} value={from} onChange={(event) => setFrom(event.target.value)} options={options} />
        <Select label={t.into} value={into} onChange={(event) => setInto(event.target.value)} options={options} />
      </div>
    </Dialog>
  );
}

/** Takes some passages of a person and gives them to a new one. */
export function SplitSpeaker(props: {
  media: string;
  layer: string;
  speakers: Speaker[];
  segments: Segment[];
  onClose: () => void;
}) {
  const { media, layer, speakers, segments, onClose } = props;
  const text = useText();
  const t = text.speakers;
  const words = useWords();
  const { library, run } = useDesk();
  const [of, setOf] = useState(speakers[0].id);
  const [name, setName] = useState("");
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  const list = segments.filter((one) => one.speaker === of);
  const save = () =>
    run(async () => {
      const id = await library.newSpeaker(media, name.trim() || fill(t.newName, { number: speakers.length + 1 }));
      await library.changeText(layer, { what: "speaker", ids: [...picked], speaker: id });
      onClose();
    });
  return (
    <Dialog
      open
      onClose={onClose}
      title={t.split}
      actions={
        <>
          <Button onClick={onClose}>{text.common.cancel}</Button>
          <Button variant="primary" icon="cut" disabled={!picked.size} onClick={save}>
            {fill(t.splitAction, { count: words.count(picked.size, text.editor.passages) })}
          </Button>
        </>
      }
    >
      <p>{t.splitBody}</p>
      <div className="pair">
        <Select
          label={t.splitOf}
          value={of}
          onChange={(event) => (setOf(event.target.value), setPicked(new Set()))}
          options={speakers.map((one) => ({ value: one.id, label: one.name }))}
        />
        <TextField
          label={t.splitName}
          value={name}
          placeholder={fill(t.newName, { number: speakers.length + 1 })}
          onChange={(event) => setName(event.target.value)}
        />
      </div>
      <div className="picks">
        {list.slice(0, 500).map((one) => (
          <Checkbox
            key={one.id}
            label={`${formatTime(one.from)}  ${one.text}`}
            checked={picked.has(one.id)}
            onChange={(on) => {
              const next = new Set(picked);
              if (on) next.add(one.id);
              else next.delete(one.id);
              setPicked(next);
            }}
          />
        ))}
      </div>
    </Dialog>
  );
}

/** Erases what tells the voices of a project apart. */
export function ForgetVoices({ project, onClose }: { project: string; onClose: () => void }) {
  const text = useText();
  const t = text.speakers;
  const { library, run } = useDesk();
  return (
    <Dialog
      open
      onClose={onClose}
      title={t.forgetTitle}
      actions={
        <>
          <Button onClick={onClose}>{text.common.cancel}</Button>
          <Button variant="danger" onClick={() => void run(() => library.forgetVoices(project)).then(onClose)}>
            {t.forget}
          </Button>
        </>
      }
    >
      <p>{t.forgetBody}</p>
    </Dialog>
  );
}
