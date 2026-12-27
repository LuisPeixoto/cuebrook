import { Button, Dialog, fill, Select, TextField } from "@cuebrook/ui";
import { useId, useState, type FormEvent, type ReactNode } from "react";
import { useText } from "../lib/i18n/index.tsx";
import type { Folder, Library, Project, ProjectSummary, Tag, TagColor } from "../lib/library.ts";
import { go } from "../lib/router.ts";
import { useSettings } from "../lib/desk-settings.tsx";
import { useDesk } from "../lib/use-library.tsx";
import { useNewPassword } from "./PasswordDialogs.tsx";

/** The folders in the order of the tree, each one with how deep it is. */
export function tree(folders: Folder[], parent: string | null = null, depth = 0): (Folder & { depth: number })[] {
  // A folder is never deeper than how many there are; the limit stops a circle that should not exist.
  if (depth > folders.length) return [];
  return folders
    .filter((folder) => folder.parent === parent)
    .sort((a, b) => a.name.localeCompare(b.name))
    .flatMap((folder) => [{ ...folder, depth }, ...tree(folders, folder.id, depth + 1)]);
}

export function FolderSelect(props: {
  label: string;
  folders: Folder[];
  value: string | null;
  onChange: (id: string | null) => void;
  /** A folder that cannot be chosen, with everything inside it. */ without?: string;
}) {
  const t = useText().projects;
  const { folders, without } = props;
  const all = tree(folders);
  const hidden = new Set<string>();
  for (const folder of all) {
    if (folder.id === without || (folder.parent && hidden.has(folder.parent))) hidden.add(folder.id);
  }
  return (
    <Select
      label={props.label}
      value={props.value ?? ""}
      onChange={(event) => props.onChange(event.target.value || null)}
      options={[
        { value: "", label: t.noFolder },
        ...all
          .filter((folder) => !hidden.has(folder.id))
          .map((folder) => ({ value: folder.id, label: `${"\u2003".repeat(folder.depth)}${folder.name}` })),
      ]}
    />
  );
}

/** A dialog with a form: Enter does the main action, and it closes only when it worked. */
function FormDialog(props: {
  title: string;
  action: string;
  danger?: boolean;
  disabled?: boolean;
  work: (library: Library) => Promise<unknown>;
  onClose: () => void;
  onDone?: () => void;
  children: ReactNode;
}) {
  const text = useText();
  const form = useId();
  const { library, run } = useDesk();
  const [busy, setBusy] = useState(false);
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (busy || props.disabled) return;
    setBusy(true);
    await run(() => props.work(library)).finally(() => setBusy(false));
    // A failure is told on the page, behind the dialog, so the dialog always leaves.
    props.onClose();
    props.onDone?.();
  };
  return (
    <Dialog
      open
      onClose={props.onClose}
      title={props.title}
      actions={
        <>
          <Button onClick={props.onClose}>{text.common.cancel}</Button>
          <Button
            type="submit"
            form={form}
            variant={props.danger ? "danger" : "primary"}
            disabled={props.disabled}
            busy={busy}
          >
            {props.action}
          </Button>
        </>
      }
    >
      <form id={form} className="stack" onSubmit={submit}>
        {props.children}
      </form>
    </Dialog>
  );
}

const MOST = 200;
const good = (name: string) => name.trim() !== "" && name.trim().length <= MOST;

export function NewProject(props: { folders: Folder[]; folder: string | null; onClose: () => void }) {
  const text = useText();
  const [name, setName] = useState("");
  const [folder, setFolder] = useState(props.folder);
  const fresh = useNewPassword();
  const protects = useSettings().settings.protectNew === "yes";
  return (
    <FormDialog
      title={text.home.newProject}
      action={text.common.create}
      disabled={!good(name) || (protects && !fresh.good)}
      onClose={props.onClose}
      work={async (library) => {
        const project = await library.createProject(name.trim(), folder);
        if (protects) await library.protectProject(project, fresh.password);
        go({ page: "project", project });
      }}
    >
      <TextField
        label={text.common.name}
        value={name}
        maxLength={MOST}
        autoFocus
        onChange={(event) => setName(event.target.value)}
      />
      <FolderSelect label={text.projects.folder} folders={props.folders} value={folder} onChange={setFolder} />
      {protects && (
        <>
          {fresh.fields}
          <p className="quiet text-small">{text.vault.noWayBack}</p>
        </>
      )}
    </FormDialog>
  );
}

const editOf = (project: Project) => {
  const { name, folder, description, language, tags } = project;
  return { name, folder, description, language, tags };
};

export function RenameProject({ project, onClose }: { project: ProjectSummary; onClose: () => void }) {
  const text = useText();
  const [name, setName] = useState(project.name);
  return (
    <FormDialog
      title={text.projects.rename}
      action={text.common.save}
      disabled={!good(name)}
      onClose={onClose}
      work={(library) => library.editProject(project.id, { ...editOf(project), name: name.trim() })}
    >
      <TextField
        label={text.common.name}
        value={name}
        maxLength={MOST}
        autoFocus
        onChange={(event) => setName(event.target.value)}
      />
    </FormDialog>
  );
}

export function MoveProject(props: { project: ProjectSummary; folders: Folder[]; onClose: () => void }) {
  const text = useText();
  const [folder, setFolder] = useState(props.project.folder);
  return (
    <FormDialog
      title={text.projects.move}
      action={text.projects.move}
      onClose={props.onClose}
      work={(library) => library.moveProject(props.project.id, folder)}
    >
      <FolderSelect label={text.projects.folder} folders={props.folders} value={folder} onChange={setFolder} />
    </FormDialog>
  );
}

const colors: TagColor[] = ["blue", "red", "green", "purple", "amber", "neutral"];
export const tagText = (ids: string[], tags: Tag[]) =>
  ids.flatMap((id) => tags.find((tag) => tag.id === id)?.name ?? []).join(", ");
/** The ids of the tags written with commas. New ones are created, each with the next colour. */
export async function tagIds(library: Library, written: string, tags: Tag[]): Promise<string[]> {
  const names = [...new Set(written.split(",").map((name) => name.trim()))].filter(Boolean);
  const ids: string[] = [];
  let next = tags.length;
  for (const name of names) {
    const old = tags.find((tag) => tag.name.toLowerCase() === name.toLowerCase());
    if (old) ids.push(old.id);
    else ids.push(await library.createTag(name, colors[next++ % colors.length]));
  }
  return [...new Set(ids)];
}

export function EditTags({ project, tags, onClose }: { project: ProjectSummary; tags: Tag[]; onClose: () => void }) {
  const text = useText();
  const [written, setWritten] = useState(tagText(project.tags, tags));
  return (
    <FormDialog
      title={text.projects.editTags}
      action={text.common.save}
      onClose={onClose}
      work={async (library) =>
        library.editProject(project.id, { ...editOf(project), tags: await tagIds(library, written, tags) })
      }
    >
      <TextField
        label={text.projects.tags}
        hint={text.projects.tagsHint}
        value={written}
        autoFocus
        onChange={(event) => setWritten(event.target.value)}
      />
    </FormDialog>
  );
}

export function RemoveProject({ project, onClose }: { project: ProjectSummary; onClose: () => void }) {
  const t = useText().projects;
  return (
    <FormDialog
      title={fill(t.removeTitle, { name: project.name })}
      action={t.removeForever}
      danger
      onClose={onClose}
      work={(library) => library.removeProject(project.id)}
    >
      <p>{t.removeBody}</p>
      <p className="quiet">{t.originalsSafe}</p>
    </FormDialog>
  );
}

/** Creates a folder, or changes the name and the place of one. */
export function EditFolder(props: { folders: Folder[]; folder?: Folder; parent?: string | null; onClose: () => void }) {
  const text = useText();
  const { folder } = props;
  const [name, setName] = useState(folder?.name ?? "");
  const [parent, setParent] = useState(folder ? folder.parent : (props.parent ?? null));
  const work = async (library: Library) => {
    if (!folder) return library.createFolder(name.trim(), parent);
    if (folder.name !== name.trim()) await library.renameFolder(folder.id, name.trim());
    if (folder.parent !== parent) await library.moveFolder(folder.id, parent);
  };
  return (
    <FormDialog
      title={folder ? text.projects.renameFolder : text.projects.newFolder}
      action={folder ? text.common.save : text.common.create}
      disabled={!good(name)}
      onClose={props.onClose}
      work={work}
    >
      <TextField
        label={text.common.name}
        value={name}
        maxLength={MOST}
        autoFocus
        onChange={(event) => setName(event.target.value)}
      />
      <FolderSelect
        label={text.projects.parent}
        folders={props.folders}
        without={folder?.id}
        value={parent}
        onChange={setParent}
      />
    </FormDialog>
  );
}

export function RemoveFolder({ folder, onClose }: { folder: Folder; onClose: () => void }) {
  const t = useText().projects;
  return (
    <FormDialog
      title={fill(t.removeFolderTitle, { name: folder.name })}
      action={t.removeFolder}
      danger
      onClose={onClose}
      onDone={() => go({ page: "projects" })}
      work={(library) => library.removeFolder(folder.id)}
    >
      <p>{t.removeFolderBody}</p>
    </FormDialog>
  );
}

export function RemoveMedia({ id, name, onClose }: { id: string; name: string; onClose: () => void }) {
  const t = useText().project;
  return (
    <FormDialog
      title={fill(t.removeMediaTitle, { name })}
      action={t.removeMedia}
      danger
      onClose={onClose}
      work={(library) => library.removeMedia(id)}
    >
      <p>{t.removeMediaBody}</p>
    </FormDialog>
  );
}
