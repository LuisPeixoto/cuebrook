import { Button, Dialog, fill, KeyValues } from "@cuebrook/ui";
import { useText } from "../lib/i18n/index.tsx";
import type { Media } from "../lib/library.ts";

/** What to do about a file that is away, changed, or could not be prepared. */
export function MediaDialog(props: { media: Media; onFind: () => void; onAgain: () => void; onClose: () => void }) {
  const text = useText();
  const t = text.project;
  const { media } = props;
  const kind = media.source === "here" ? "failed" : media.source;
  return (
    <Dialog
      open
      onClose={props.onClose}
      title={fill(t[`${kind}Title`], { name: media.name })}
      actions={
        <>
          <Button onClick={props.onClose}>{kind === "missing" ? t.keep : text.common.close}</Button>
          {kind === "failed" ? (
            <Button variant="primary" onClick={props.onAgain}>
              {t.prepareAgain}
            </Button>
          ) : (
            <Button variant="primary" onClick={props.onFind}>
              {t.find}
            </Button>
          )}
        </>
      }
    >
      <p>{t[`${kind}Body`]}</p>
      <KeyValues items={[{ label: t.lastPlace, value: <span className="path">{media.path}</span> }]} />
    </Dialog>
  );
}
