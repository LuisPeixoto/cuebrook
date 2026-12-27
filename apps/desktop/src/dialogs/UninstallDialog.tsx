import { Button, Checkbox, Dialog, fill, KeyValues, Notice } from "@cuebrook/ui";
import { useState } from "react";
import { useText } from "../lib/i18n/index.tsx";
import type { Keep } from "../lib/plugins.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

/** What stays in the computer. It starts with what cannot be made again. */
export function UninstallDialog({ onClose }: { onClose: () => void }) {
  const text = useText();
  const t = text.uninstall;
  const words = useWords();
  const { library, run } = useDesk();
  const { value, again } = useRead((library) => library.readLeaving(), "leaving");
  const [keep, setKeep] = useState<Keep>({ projects: true, choices: true, models: false, keys: false });
  const [backup, setBackup] = useState(true);
  const [busy, setBusy] = useState(false);
  if (!value) return null;
  const { parts } = value;
  const set = (part: Partial<Keep>) => setKeep({ ...keep, ...part });
  const freed =
    parts.rest +
    (keep.projects ? 0 : parts.projects) +
    (keep.choices ? 0 : parts.choices) +
    (keep.models ? 0 : parts.models);
  const go = async () => {
    setBusy(true);
    await run(async () => {
      if (backup && !value.backup && !(await library.chooseBackupFolder(text.backup.folder))) return;
      await library.uninstall(keep, backup);
    });
    setBusy(false);
    again();
  };
  return (
    <Dialog
      open
      onClose={onClose}
      title={t.title}
      actions={
        <>
          <Button onClick={onClose}>{text.common.cancel}</Button>
          <Button variant="primary" busy={busy} onClick={go}>
            {t.go}
          </Button>
        </>
      }
    >
      <p>{t.body}</p>
      <Checkbox
        label={fill(t.projects, { size: words.size(parts.projects) })}
        hint={<span className="path">{value.home}</span>}
        checked={keep.projects}
        onChange={(projects) => set({ projects })}
      />
      <Checkbox
        label={t.choices}
        hint={words.size(parts.choices)}
        checked={keep.choices}
        onChange={(choices) => set({ choices })}
      />
      <Checkbox
        label={fill(t.models, { size: words.size(parts.models) })}
        hint={t.modelsHint}
        checked={keep.models}
        onChange={(models) => set({ models })}
      />
      <Checkbox
        label={t.keys}
        hint={keep.keys ? t.keysStay : t.keysGo}
        checked={keep.keys}
        onChange={(keys) => set({ keys })}
      />
      <Checkbox
        label={t.backup}
        hint={value.backup ? <span className="path">{value.backup}</span> : t.backupAsks}
        checked={backup}
        onChange={setBackup}
      />
      {!keep.projects && <Notice tone="warning" title={backup ? t.losesOpen : t.loses} />}
      <KeyValues items={[{ label: t.freed, value: words.size(freed) }]} />
      {!value.itself && <p className="quiet text-small">{value.system === "linux" ? t.byPackage : t.byHand}</p>}
    </Dialog>
  );
}
