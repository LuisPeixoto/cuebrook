import { fill, formatTime, Palette, type PaletteItem } from "@cuebrook/ui";
import { useEffect, useState } from "react";
import { useKeyNames } from "../lib/desk-settings.tsx";
import { useText } from "../lib/i18n/index.tsx";
import { go, hrefOf } from "../lib/router.ts";
import { useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";
import { momentHref } from "./Library.tsx";

/** What was said, projects, files, terms and commands, from any screen. */
export function SearchAll({ media, onClose }: { media?: string; onClose: () => void }) {
  const text = useText();
  const t = text.search;
  const words = useWords();
  const names = useKeyNames();
  const [typed, setTyped] = useState("");
  const [asked, setAsked] = useState("");
  useEffect(() => {
    const timer = setTimeout(() => setAsked(typed.trim()), 120);
    return () => clearTimeout(timer);
  }, [typed]);
  const found = useRead(async (library) => {
    if (asked.length < 2) return { said: [], files: [], terms: [] };
    const [said, files, glossaries] = await Promise.all([
      library.findText({ in: "everything" }, { text: asked, case: false, whole: false, similar: false }),
      library.findFiles(asked),
      library.readGlossaries(),
    ]);
    const has = (value: string) => value.toLowerCase().includes(asked.toLowerCase());
    const terms = glossaries.flatMap((glossary) =>
      glossary.terms
        .filter((term) => has(term.text) || Object.values(term.translations).some(has))
        .map((term) => ({ term, glossary })),
    );
    return { said: said.slice(0, 5), files: files.slice(0, 4), terms: terms.slice(0, 3) };
  }, `all ${asked}`).value;
  const projects = useRead((library) => library.read(), "library").value?.projects;
  const has = (value: string) => value.toLowerCase().includes(typed.trim().toLowerCase());
  const places = asked
    ? (projects?.filter((one) => one.shelf.shelf === "active" && has(one.name)).slice(0, 4) ?? [])
    : [];
  const commands: (PaletteItem & { title: string; href: string })[] = [
    {
      id: "transcribe",
      icon: "wave",
      title: text.transcribe.title,
      keys: names("transcribe"),
      href: hrefOf({ page: "transcribe" }),
    },
    { id: "import", icon: "plus", title: text.importing.title, href: hrefOf({ page: "import" }) },
    { id: "library", icon: "book", title: text.nav.library, href: hrefOf({ page: "library" }) },
    { id: "projects", icon: "folder", title: text.nav.projects, href: hrefOf({ page: "projects" }) },
    { id: "tasks", icon: "list", title: text.nav.tasks, keys: names("tasks"), href: hrefOf({ page: "tasks" }) },
    { id: "models", icon: "cube", title: text.nav.models, href: hrefOf({ page: "models" }) },
    { id: "glossaries", icon: "tag", title: text.nav.glossaries, href: hrefOf({ page: "glossaries" }) },
    { id: "subtitles", icon: "captions", title: text.subtitles.title, href: hrefOf({ page: "subtitles" }) },
    { id: "backup", icon: "down", title: text.nav.backup, href: hrefOf({ page: "backup" }) },
    {
      id: "shortcuts",
      icon: "gear",
      title: text.shortcuts.title,
      href: hrefOf({ page: "settings", section: "shortcuts" }),
    },
    { id: "settings", icon: "gear", title: text.nav.settings, href: hrefOf({ page: "settings", section: "general" }) },
  ];
  const hrefs = new Map<string, string>(commands.map((one) => [one.id, one.href]));
  const put = (item: PaletteItem, href: string) => {
    hrefs.set(item.id, href);
    return item;
  };
  const groups = [
    {
      id: "said",
      label: t.said,
      items: (found?.said ?? []).map((one, at) =>
        put(
          {
            id: `said ${at}`,
            icon: "mic",
            title: one.pieces.map((piece, i) => (piece.hit ? <mark key={i}>{piece.text}</mark> : piece.text)),
            detail: [one.mediaName, one.projectName, formatTime(one.segment.from)].join(", "),
          },
          momentHref(one),
        ),
      ),
    },
    {
      id: "places",
      label: t.places,
      items: [
        ...places.map((one) =>
          put(
            { id: one.id, icon: "folder", title: one.name, detail: words.count(one.media, text.counts.media) },
            hrefOf({ page: "project", project: one.id }),
          ),
        ),
        ...(found?.files ?? []).map((one) =>
          put(
            {
              id: one.media,
              icon: "film",
              title: one.name,
              detail: `${one.projectName}, ${words.duration(one.duration)}`,
            },
            hrefOf({ page: "media", media: one.media, step: "transcript" }),
          ),
        ),
      ],
    },
    {
      id: "terms",
      label: t.terms,
      items: (found?.terms ?? []).map(({ term, glossary }) =>
        put(
          {
            id: `term ${term.id}`,
            icon: "tag",
            title: [term.text, ...Object.values(term.translations)].join(", "),
            detail: glossary.name,
          },
          hrefOf({ page: "glossaries" }, { glossary: glossary.id }),
        ),
      ),
    },
    {
      id: "commands",
      label: t.commands,
      items: [
        ...commands.filter((one) => has(one.title)).slice(0, typed.trim() ? 4 : commands.length),
        ...(asked && media
          ? [
              put(
                {
                  id: "replace",
                  icon: "search",
                  title: fill(t.replace, { text: asked }),
                  detail: t.replaceHint,
                  keys: names("find"),
                },
                hrefOf({ page: "media", media, step: "find" }, { q: asked }),
              ),
            ]
          : []),
        ...(asked
          ? [
              put(
                { id: "glossary", icon: "plus", title: fill(t.glossary, { text: asked }) },
                hrefOf({ page: "glossaries" }, { term: asked }),
              ),
            ]
          : []),
      ],
    },
  ];
  const leave = (href: string) => {
    onClose();
    location.hash = href;
  };
  return (
    <Palette
      open
      onClose={onClose}
      label={t.label}
      value={typed}
      onChange={setTyped}
      groups={groups}
      onPick={(id) => leave(hrefs.get(id)!)}
      enter={t.enter}
      empty={t.empty}
      close={t.close}
      footer={
        <>
          <span>{t.choose}</span>
          <span>{t.open}</span>
          <a
            href={hrefOf({ page: "library" }, asked ? { q: asked } : {})}
            onClick={() => {
              onClose();
              go({ page: "library" }, asked ? { q: asked } : {});
            }}
          >
            {t.library}
          </a>
        </>
      }
    />
  );
}
