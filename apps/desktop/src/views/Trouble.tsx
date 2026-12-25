import { Button, EmptyState } from "@cuebrook/ui";
import { Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { LibraryState } from "../lib/library.ts";
import { useDesk } from "../lib/use-library.tsx";

/** The library did not open. Each reason has its own way out, and none of them erases anything. */
export function Trouble({ state, onAgain }: { state: LibraryState; onAgain: () => void }) {
  const t = useText().trouble;
  const text = useText();
  const { library, run } = useDesk();
  const code = state.problem?.code;
  const known = code === "library-damaged" || code === "library-newer" || code === "already-open" ? code : "other";
  const body = {
    "library-damaged": state.backups ? t.damagedBody : t.damagedNoCopy,
    "library-newer": t.newerBody,
    "already-open": t.openBody,
    other: t.otherBody,
  }[known];
  const restore = async () => {
    await run(() => library.restoreBackup());
    onAgain();
  };
  return (
    <div className="alone">
      <h1 className="cb-hidden">{text.nav.projects}</h1>
      <EmptyState
        title={t[known]}
        actions={
          <>
            {known === "library-damaged" && state.backups > 0 && (
              <Button variant="primary" onClick={restore}>
                {t.restore}
              </Button>
            )}
            <Button onClick={() => run(() => library.openFolder("home"))}>{text.privacy.openHome}</Button>
          </>
        }
      >
        {body}
      </EmptyState>
      <Ready />
    </div>
  );
}
