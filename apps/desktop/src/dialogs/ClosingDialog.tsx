import { Button, Dialog } from "@cuebrook/ui";
import { useState } from "react";
import { useText } from "../lib/i18n/index.tsx";
import { go } from "../lib/router.ts";
import { useDesk } from "../lib/use-library.tsx";

/** Asked when the window is closed in the middle of a recording. Nothing is lost by accident. */
export function ClosingDialog({ onClose }: { onClose: () => void }) {
  const text = useText().record;
  const { library, run } = useDesk();
  const [busy, setBusy] = useState(false);
  const finish = async () => {
    setBusy(true);
    const media = await run(() => library.finishRecording());
    onClose();
    if (media) go({ page: "media", media, step: "audio" });
  };
  return (
    <Dialog
      open
      onClose={onClose}
      title={text.closingTitle}
      actions={
        <>
          <Button onClick={onClose}>{text.closingStay}</Button>
          <Button variant="primary" busy={busy} onClick={() => void finish()}>
            {text.finish}
          </Button>
        </>
      }
    >
      <p>{text.closingBody}</p>
    </Dialog>
  );
}
