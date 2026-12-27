import {
  Button,
  Chip,
  cx,
  DataTable,
  fill,
  Icon,
  MenuButton,
  PageHeader,
  Panel,
  Segmented,
  Select,
  type Column,
  type MenuItem,
} from "@cuebrook/ui";
import { useEffect, useRef, useState } from "react";
import { Reading, Ready } from "../App.tsx";
import {
  EditFolder,
  EditTags,
  MoveProject,
  NewProject,
  RemoveFolder,
  RemoveProject,
  RenameProject,
  tree,
} from "../dialogs/ProjectDialogs.tsx";
import { OpenVault } from "../dialogs/PasswordDialogs.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Folder, LibraryView, ProjectSummary, TagColor, Vault } from "../lib/library.ts";
import { go, hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";
import { ProjectCard } from "./Home.tsx";
import { Star } from "./Star.tsx";

const tones = {
  neutral: "neutral",
  red: "accent",
  blue: "info",
  green: "positive",
  amber: "warning",
  purple: "violet",
} as const;
export const toneOf = (color: TagColor) => tones[color];
const DAY = 24 * 60 * 60 * 1000;

type Shelf = "all" | "favorites" | "archived" | "bin";
const shelves: Shelf[] = ["favorites", "archived", "bin"];
type Open =
  | { what: "new" }
  | { what: "rename" | "tags" | "move" | "remove"; project: ProjectSummary }
  | { what: "vault"; vault: Vault }
  | { what: "folder"; folder?: Folder }
  | { what: "remove-folder"; folder: Folder };

/** The projects of a place. A folder shows what is in the folders inside it too. */
function inside(view: LibraryView, shelf: Shelf, folder: string | null, tag: string | null): ProjectSummary[] {
  const all = tree(view.folders);
  const wanted = new Set(folder ? [folder] : []);
  for (const one of all) if (one.parent && wanted.has(one.parent)) wanted.add(one.id);
  return view.projects.filter((project) => {
    const place = project.shelf.shelf;
    if (shelf === "archived" || shelf === "bin") return place === shelf;
    if (place !== "active" || (shelf === "favorites" && !project.favorite)) return false;
    return (!folder || (project.folder !== null && wanted.has(project.folder))) && (!tag || project.tags.includes(tag));
  });
}

export function Projects({ query }: { query: URLSearchParams }) {
  const text = useText();
  const t = text.projects;
  const words = useWords();
  const { library, run } = useDesk();
  const { value, problem } = useRead((library) => library.read(), "library");
  const [open, setOpen] = useState<Open | null>(null);
  const [shape, setShape] = useState<"list" | "grid">("list");
  const [order, setOrder] = useState<keyof typeof t.orders>("changed");
  const drag = useDrag((project, folder) => void run(() => library.moveProject(project, folder)));
  if (!value) return <Reading problem={problem} />;

  const shelf = (shelves.find((one) => one === query.get("shelf")) ?? "all") as Shelf;
  const folder = shelf === "all" ? (value.folders.find((one) => one.id === query.get("folder")) ?? null) : null;
  const tag = value.tags.find((one) => one.id === query.get("tag")) ?? null;
  const active = inside(value, "all", null, null);
  const shown = inside(value, shelf, folder?.id ?? null, tag?.id ?? null).sort((a, b) =>
    order === "name" ? a.name.localeCompare(b.name) : b[order] - a[order],
  );
  const place = folder?.name ?? tag?.name ?? t[shelf];
  const close = () => setOpen(null);
  const guarded = new Set(value.vaults.map((one) => one.project));
  const closed = value.vaults.filter((one) => one.closed !== null);

  const items = (project: ProjectSummary): MenuItem[] => {
    if (project.shelf.shelf === "bin") {
      return [
        { id: "restore", label: t.restore },
        { id: "remove", label: t.removeForever, danger: true },
      ];
    }
    return [
      { id: "open", label: t.open },
      { id: "duplicate", label: t.duplicate },
      { id: "rename", label: t.rename },
      { id: "tags", label: t.editTags },
      { id: "move", label: t.move },
      { id: "share", label: text.project.share },
      ...(guarded.has(project.id) ? [{ id: "close", label: text.vault.close }] : []),
      { id: "archive", label: project.shelf.shelf === "archived" ? t.unarchive : t.archive },
      { id: "bin", label: t.toBin, danger: true },
    ];
  };
  const pick = (project: ProjectSummary, id: string) => {
    if (id === "open") go({ page: "project", project: project.id });
    if (id === "rename" || id === "tags" || id === "move" || id === "remove") setOpen({ what: id, project });
    if (id === "duplicate") {
      void run(() => library.duplicateProject(project.id, fill(t.copyOf, { name: project.name })));
    }
    if (id === "archive") void run(() => library.archiveProject(project.id, project.shelf.shelf !== "archived"));
    if (id === "bin") void run(() => library.binProject(project.id));
    if (id === "close") void run(() => library.closeProject(project.id));
    if (id === "share") go({ page: "backup" }, { project: project.id });
    if (id === "restore") void run(() => library.unbinProject(project.id));
  };

  const columns: Column<ProjectSummary>[] = [
    {
      id: "name",
      label: t.project,
      width: 27,
      render: (project) => (
        <span className="project-name" {...drag.handle(project)}>
          <Star project={project} />
          {shelf === "bin" ? (
            project.name
          ) : (
            <a href={hrefOf({ page: "project", project: project.id })} draggable={false}>
              {project.name}
            </a>
          )}
          {guarded.has(project.id) && <Icon name="lock" size={14} label={text.vault.encrypt} />}
        </span>
      ),
    },
    {
      id: "tags",
      label: t.tags,
      width: 18,
      render: (project) => (
        <span className="chips">
          {value.tags
            .filter((one) => project.tags.includes(one.id))
            .map((one) => (
              <Chip key={one.id}>{one.name}</Chip>
            ))}
        </span>
      ),
    },
    { id: "media", label: t.media, width: 9, align: "end", render: (project) => words.number(project.media) },
    {
      id: "duration",
      label: t.duration,
      width: 12,
      align: "end",
      render: (project) => (project.media ? words.duration(project.duration) : ""),
    },
    { id: "created", label: t.created, width: 13, render: (project) => words.date(project.created) },
    shelf === "bin"
      ? {
          id: "leaves",
          label: t.leaves,
          width: 14,
          render: ({ shelf }) => {
            const since = shelf.shelf === "bin" ? shelf.since : 0;
            return words.count(Math.max(0, Math.ceil(30 - (Date.now() - since) / DAY)), text.counts.days);
          },
        }
      : { id: "changed", label: t.changed, width: 14, render: (project) => words.when(project.changed) },
    {
      id: "actions",
      label: "",
      width: 7,
      align: "end",
      render: (project) => <MenuButton name={project.name} items={items(project)} onPick={(id) => pick(project, id)} />,
    },
  ];

  const row = (href: string, label: string, count: number, on: boolean, depth = 0, target?: string | null) => (
    <a
      className={cx("place", target !== undefined && drag.over === (target ?? "") && "is-over")}
      style={{ paddingInlineStart: `calc(var(--space-2) + ${depth} * var(--space-panel))` }}
      href={href}
      aria-current={on ? "true" : undefined}
      data-drop={target === undefined ? undefined : (target ?? "")}
    >
      <Icon name="folder" size={16} />
      <span>{label}</span>
      <small>{words.number(count)}</small>
    </a>
  );

  return (
    <>
      <PageHeader
        title={text.nav.projects}
        description={fill(t.description, {
          projects: words.count(active.length, text.counts.projects),
          folders: words.count(value.folders.length, text.counts.folders),
        })}
        actions={
          <Button variant="primary" icon="plus" onClick={() => setOpen({ what: "new" })}>
            {text.home.newProject}
          </Button>
        }
      />
      <div className="library">
        <nav className="places" aria-label={t.folders}>
          <div className="line">
            <h2 className="text-small quiet-title">{t.folders}</h2>
            <button
              type="button"
              className="add"
              aria-label={t.newFolder}
              title={t.newFolder}
              onClick={() => setOpen({ what: "folder" })}
            >
              <Icon name="plus" size={16} />
            </button>
          </div>
          {row(hrefOf({ page: "projects" }), t.all, active.length, shelf === "all" && !folder && !tag, 0, null)}
          {tree(value.folders).map((one) => (
            <div key={one.id} className="place-line">
              {row(
                hrefOf({ page: "projects" }, { folder: one.id }),
                one.name,
                inside(value, "all", one.id, null).length,
                folder?.id === one.id,
                one.depth,
                one.id,
              )}
              <MenuButton
                name={fill(t.folderActions, { name: one.name })}
                items={[
                  { id: "edit", label: t.renameFolder },
                  { id: "remove", label: t.removeFolder, danger: true },
                ]}
                onPick={(id) => setOpen({ what: id === "edit" ? "folder" : "remove-folder", folder: one })}
              />
            </div>
          ))}
          {value.tags.length > 0 && (
            <>
              <h2 className="text-small quiet-title">{t.tags}</h2>
              <div className="chips">
                {value.tags.map((one) => (
                  <a
                    key={one.id}
                    className="tag-link"
                    href={hrefOf({ page: "projects" }, tag?.id === one.id ? {} : { tag: one.id })}
                    aria-current={tag?.id === one.id ? "true" : undefined}
                    aria-label={fill(t.filterTag, { name: one.name })}
                  >
                    <Chip tone={toneOf(one.color)}>{one.name}</Chip>
                  </a>
                ))}
              </div>
            </>
          )}
          <hr />
          {shelves.map((one) => (
            <div key={one}>
              {row(
                hrefOf({ page: "projects" }, { shelf: one }),
                t[one],
                inside(value, one, null, null).length,
                shelf === one,
              )}
            </div>
          ))}
          <p className="quiet text-small">{t.binHint}</p>
        </nav>
        <div className="stack">
          <div className="tools">
            <Segmented
              label={t.view}
              options={[
                { value: "list", label: t.list },
                { value: "grid", label: t.grid },
              ]}
              value={shape}
              onChange={(value) => setShape(value as typeof shape)}
            />
            <Select
              label={t.order}
              hideLabel
              value={order}
              options={Object.entries(t.orders).map(([value, label]) => ({ value, label }))}
              onChange={(event) => setOrder(event.target.value as typeof order)}
            />
            <span className="quiet end">
              {fill(t.inPlace, { projects: words.count(shown.length, text.counts.projects), place })}
            </span>
          </div>
          {shape === "list" ? (
            <div className="table-box">
              <DataTable
                caption={fill(t.inPlace, { projects: text.nav.projects, place })}
                columns={columns}
                rows={shown}
                rowKey={(project) => project.id}
                empty={t.empty}
                minWidth={860}
              />
            </div>
          ) : shown.length ? (
            <ul className="project-cards">
              {shown.map((project) => (
                <ProjectCard key={project.id} project={project} />
              ))}
            </ul>
          ) : (
            <p className="quiet">{t.empty}</p>
          )}
          {shelf === "all" && <p className="quiet">{t.hint}</p>}
          {shelf === "all" && !folder && !tag && closed.length > 0 && (
            <Panel title={text.vault.closed}>
              <DataTable
                caption={text.vault.closed}
                rows={closed}
                rowKey={(one) => one.project}
                columns={[
                  {
                    id: "name",
                    label: t.project,
                    width: 40,
                    render: (one) => (
                      <span className="project-name">
                        <Icon name="lock" size={16} />
                        <a href={hrefOf({ page: "project", project: one.project })}>{one.name}</a>
                      </span>
                    ),
                  },
                  { id: "media", label: t.media, width: 12, align: "end", render: (one) => words.number(one.media) },
                  { id: "when", label: text.vault.lastOpen, width: 26, render: (one) => words.when(one.closed!) },
                  {
                    id: "open",
                    label: "",
                    width: 22,
                    align: "end",
                    render: (one) => <Button onClick={() => setOpen({ what: "vault", vault: one })}>{t.open}</Button>,
                  },
                ]}
              />
            </Panel>
          )}
        </div>
      </div>
      {drag.ghost}
      {open?.what === "vault" && <OpenVault vault={open.vault} onClose={close} />}
      {open?.what === "new" && <NewProject folders={value.folders} folder={folder?.id ?? null} onClose={close} />}
      {open?.what === "rename" && <RenameProject project={open.project} onClose={close} />}
      {open?.what === "tags" && <EditTags project={open.project} tags={value.tags} onClose={close} />}
      {open?.what === "move" && <MoveProject project={open.project} folders={value.folders} onClose={close} />}
      {open?.what === "remove" && <RemoveProject project={open.project} onClose={close} />}
      {open?.what === "folder" && (
        <EditFolder folders={value.folders} folder={open.folder} parent={folder?.id} onClose={close} />
      )}
      {open?.what === "remove-folder" && <RemoveFolder folder={open.folder} onClose={close} />}
      <Ready />
    </>
  );
}

/**
 * Takes a project to a folder with the pointer. The dragging of the browser is not used: on Windows it does not exist while the
 * window receives files from outside. The menu of each project does the same with the keyboard.
 */
function useDrag(drop: (project: string, folder: string | null) => void) {
  const [state, setState] = useState<{ name: string; x: number; y: number; over: string | null } | null>(null);
  const moved = useRef(false);
  const stop = useRef(() => {});
  useEffect(() => () => stop.current(), []);
  const folderAt = (event: PointerEvent) =>
    document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>("[data-drop]")?.dataset.drop ?? null;

  const start = (project: ProjectSummary, from: { x: number; y: number }) => {
    moved.current = false;
    // The window listens, and not the name: a quick hand leaves the name before the first movement arrives.
    const listening = new AbortController();
    const { signal } = listening;
    stop.current = () => listening.abort();
    const end = () => {
      listening.abort();
      setState(null);
    };
    addEventListener(
      "pointermove",
      (event) => {
        if (!moved.current && Math.hypot(event.clientX - from.x, event.clientY - from.y) < 6) return;
        moved.current = true;
        setState({ name: project.name, x: event.clientX, y: event.clientY, over: folderAt(event) });
      },
      { signal },
    );
    addEventListener(
      "pointerup",
      (event) => {
        const target = moved.current ? folderAt(event) : null;
        end();
        if (target !== null && (target || null) !== project.folder) drop(project.id, target || null);
      },
      { signal },
    );
    addEventListener("pointercancel", end, { signal });
    addEventListener("keydown", (event) => event.key === "Escape" && end(), { signal });
  };
  return {
    over: state?.over ?? null,
    ghost: state && (
      <div className="ghost" style={{ left: state.x, top: state.y }} aria-hidden="true">
        {state.name}
      </div>
    ),
    handle: (project: ProjectSummary) => ({
      onPointerDown(event: { button: number; clientX: number; clientY: number }) {
        if (event.button === 0 && project.shelf.shelf === "active") {
          start(project, { x: event.clientX, y: event.clientY });
        }
      },
      // Letting go over the name it started from is the end of a drag, not a click on the link.
      onClickCapture(event: { preventDefault(): void }) {
        if (moved.current) event.preventDefault();
        moved.current = false;
      },
    }),
  };
}
