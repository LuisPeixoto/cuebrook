import { Button, Checkbox, Dialog, Segmented } from "@cuebrook/ui";
import { useState } from "react";
import { useText } from "../lib/i18n/index.tsx";
import type { Layer, SubtitleFormat } from "../lib/library.ts";
import { useDesk } from "../lib/use-library.tsx";

const formats = ["txt", "srt", "vtt", "ass", "csv", "json"] as const;

/** Saves or copies a text, alone or with the one it was made from. */
export function ExportText(props: {
  layer: Pick<Layer, "id" | "media" | "language">;
  original?: Layer;
  name?: string;
  onClose: () => void;
}) {
  const { layer, original, onClose } = props;
  const text = useText();
  const t = text.task;
  const { library, run } = useDesk();
  const [format, setFormat] = useState<SubtitleFormat>("srt");
  const [times, setTimes] = useState(false);
  const [both, setBoth] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const ask = { layer: layer.id, beside: both && original ? original.id : null, format, times };
  const save = () =>
    run(async () => {
      const name = props.name ?? (await library.readMedia(layer.media)).name;
      const done = await library.exportText(ask, original ? `${name} (${layer.language})` : name, t.save);
      setSaid(done ? t.exported : null);
    });
  const copy = () =>
    run(async () => {
      await navigator.clipboard.writeText(await library.readText(ask));
      setSaid(t.copied);
    });
  return (
    <Dialog
      open
      onClose={onClose}
      title={t.export}
      actions={
        <>
          <Button onClick={onClose}>{text.problems.close}</Button>
          <Button icon="copy" onClick={copy}>
            {t.copy}
          </Button>
          <Button variant="primary" icon="down" onClick={save}>
            {t.save}
          </Button>
        </>
      }
    >
      <Segmented
        label={t.format}
        showLabel
        value={format}
        onChange={(value) => (setFormat(value as SubtitleFormat), setSaid(null))}
        options={formats.map((value) => ({ value, label: value.toUpperCase() }))}
      />
      {format === "txt" && <Checkbox label={t.times} checked={times} onChange={setTimes} />}
      {original && <Checkbox label={t.both} hint={t.bothHint} checked={both} onChange={setBoth} />}
      <p role="status" className="quiet text-small">
        {said}
      </p>
    </Dialog>
  );
}
