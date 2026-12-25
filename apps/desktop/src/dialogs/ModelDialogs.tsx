import { Button, Dialog, fill } from "@cuebrook/ui";
import { useText } from "../lib/i18n/index.tsx";
import type { Model } from "../lib/library.ts";
import { useDesk } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

export function RemoveModel({ model, onClose }: { model: Model; onClose: () => void }) {
  const text = useText();
  const t = text.models;
  const words = useWords();
  const { library, run } = useDesk();
  return (
    <Dialog
      open
      onClose={onClose}
      title={fill(t.removeTitle, { name: model.name })}
      actions={
        <>
          <Button onClick={onClose}>{text.common.cancel}</Button>
          <Button
            variant="danger"
            onClick={async () => {
              await run(() => library.removeModel(model.id));
              onClose();
            }}
          >
            {t.remove}
          </Button>
        </>
      }
    >
      <p>{fill(t.removeBody, { size: words.size(model.size) })}</p>
    </Dialog>
  );
}

/** The model needs more memory than there is now. It is said before it is loaded, with a smaller one at hand. */
export function LowMemory(props: {
  model: Model;
  free: number;
  smaller?: Model;
  onSmaller: () => void;
  onAnyway: () => void;
  onClose: () => void;
}) {
  const text = useText();
  const t = text.transcribe;
  const words = useWords();
  const { model, free, smaller } = props;
  return (
    <Dialog
      open
      onClose={props.onClose}
      title={t.memoryTitle}
      actions={
        <>
          <Button onClick={props.onClose}>{text.common.cancel}</Button>
          <Button onClick={props.onAnyway}>{t.anyway}</Button>
          {smaller && (
            <Button variant="primary" onClick={props.onSmaller}>
              {fill(t.smaller, { name: smaller.name })}
            </Button>
          )}
        </>
      }
    >
      <p>{fill(t.memoryBody, { name: model.name, memory: words.size(model.memory), free: words.size(free) })}</p>
    </Dialog>
  );
}
