import { Button, Dialog, fill, Icon, Notice, PageHeader, Panel, TextField } from "@cuebrook/ui";
import { useId, useState, type FormEvent, type ReactNode } from "react";
import { Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import { problemOf, type Library, type Vault } from "../lib/library.ts";
import { go } from "../lib/router.ts";
import { useDesk } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

const SHORTEST = 8;
const long = (password: string) => [...password].length >= SHORTEST;

/** A new password, twice. Nothing can bring back what was closed with a mistake in it. */
export function useNewPassword() {
  const t = useText().vault;
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const field = { type: "password", autoComplete: "new-password", spellCheck: false } as const;
  return {
    password,
    good: long(password) && password === again,
    fields: (
      <>
        <TextField
          {...field}
          label={t.newPassword}
          hint={t.passwordHint}
          value={password}
          onChange={(event) => setPassword(event.target.value)}
        />
        <TextField
          {...field}
          label={t.again}
          value={again}
          error={again && password !== again ? t.different : undefined}
          onChange={(event) => setAgain(event.target.value)}
        />
      </>
    ),
  };
}

/** A dialog that stays when the password is wrong, with the reason beside it. */
function PasswordDialog(props: {
  title: string;
  action: string;
  danger?: boolean;
  /** It asks for the password that there is. */ asks?: boolean;
  disabled?: boolean;
  work: (library: Library, password: string) => Promise<unknown>;
  onClose: () => void;
  children?: ReactNode;
}) {
  const text = useText();
  const form = useId();
  const { library, run } = useDesk();
  const [password, setPassword] = useState("");
  const [wrong, setWrong] = useState(false);
  const [busy, setBusy] = useState(false);
  const off = props.disabled || (props.asks && !password);
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (busy || off) return;
    setBusy(true);
    setWrong(false);
    try {
      await props.work(library, password);
      props.onClose();
    } catch (error) {
      if (problemOf(error).code === "wrong-password") setWrong(true);
      else {
        props.onClose();
        void run(() => Promise.reject(error));
      }
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog
      open
      onClose={props.onClose}
      title={props.title}
      actions={
        <>
          <Button onClick={props.onClose}>{text.common.cancel}</Button>
          <Button type="submit" form={form} variant={props.danger ? "danger" : "primary"} disabled={off} busy={busy}>
            {props.action}
          </Button>
        </>
      }
    >
      <form id={form} className="stack" onSubmit={submit}>
        {props.asks && (
          <TextField
            label={text.vault.password}
            type="password"
            autoComplete="current-password"
            autoFocus
            value={password}
            error={wrong ? text.failures["wrong-password"] : undefined}
            onChange={(event) => setPassword(event.target.value)}
          />
        )}
        {props.children}
      </form>
    </Dialog>
  );
}

export function ProtectProject({ project, name, onClose }: { project: string; name: string; onClose: () => void }) {
  const t = useText().vault;
  const fresh = useNewPassword();
  return (
    <PasswordDialog
      title={fill(t.protectTitle, { name })}
      action={t.protect}
      disabled={!fresh.good}
      onClose={onClose}
      work={(library) => library.protectProject(project, fresh.password)}
    >
      <Notice tone="warning" title={t.noWayBack} />
      {fresh.fields}
      <p className="quiet text-small">{t.what}</p>
    </PasswordDialog>
  );
}

export function UnprotectProject({ project, name, onClose }: { project: string; name: string; onClose: () => void }) {
  const t = useText().vault;
  return (
    <PasswordDialog
      asks
      title={fill(t.unprotectTitle, { name })}
      action={t.unprotect}
      onClose={onClose}
      work={(library, password) => library.unprotectProject(project, password)}
    >
      <p>{t.unprotectBody}</p>
    </PasswordDialog>
  );
}

export function ChangePassword({ project, onClose }: { project: string; onClose: () => void }) {
  const text = useText();
  const t = text.vault;
  const fresh = useNewPassword();
  return (
    <PasswordDialog
      asks
      title={t.change}
      action={text.common.save}
      disabled={!fresh.good}
      onClose={onClose}
      work={(library, password) => library.changePassword(project, password, fresh.password)}
    >
      {fresh.fields}
    </PasswordDialog>
  );
}

export function OpenVault({ vault, onClose }: { vault: Vault; onClose: () => void }) {
  const t = useText().vault;
  return (
    <PasswordDialog
      asks
      title={fill(t.openTitle, { name: vault.name })}
      action={t.open}
      onClose={onClose}
      work={async (library, password) => {
        await library.openProject(vault.project, password);
        go({ page: "project", project: vault.project });
      }}
    />
  );
}

export function RemoveVault({ vault, onClose }: { vault: Vault; onClose: () => void }) {
  const text = useText();
  return (
    <PasswordDialog
      danger
      title={fill(text.vault.removeTitle, { name: vault.name })}
      action={text.projects.removeForever}
      onClose={onClose}
      work={async (library) => {
        await library.removeClosed(vault.project);
        go({ page: "projects" });
      }}
    >
      <p>{text.vault.removeBody}</p>
    </PasswordDialog>
  );
}

/** The file of a project that someone closed with a password. */
export function BringVault({ work, onClose }: { work: (password: string) => Promise<unknown>; onClose: () => void }) {
  const text = useText();
  return (
    <PasswordDialog
      asks
      title={text.vault.fileTitle}
      action={text.backup.pick}
      onClose={onClose}
      work={(_, password) => work(password)}
    >
      <p>{text.vault.fileBody}</p>
    </PasswordDialog>
  );
}

/** The page of a project that is closed: its name, and the way in. */
export function Closed({ vault }: { vault: Vault }) {
  const text = useText();
  const t = text.vault;
  const words = useWords();
  const [asked, setAsked] = useState<"open" | "remove" | null>(null);
  return (
    <>
      <PageHeader title={vault.name} description={fill(t.closedAt, { when: words.when(vault.closed ?? 0) })} />
      <Panel>
        <div className="closed">
          <Icon name="lock" size={32} />
          <p>{t.closedBody}</p>
          <p className="quiet text-small">
            {fill(t.holds, { media: words.count(vault.media, text.counts.media), size: words.size(vault.size) })}
          </p>
          <div className="cb-row">
            <Button variant="primary" onClick={() => setAsked("open")}>
              {t.open}
            </Button>
            <Button variant="danger" onClick={() => setAsked("remove")}>
              {text.projects.removeForever}
            </Button>
          </div>
        </div>
      </Panel>
      {asked === "open" && <OpenVault vault={vault} onClose={() => setAsked(null)} />}
      {asked === "remove" && <RemoveVault vault={vault} onClose={() => setAsked(null)} />}
      <Ready />
    </>
  );
}
