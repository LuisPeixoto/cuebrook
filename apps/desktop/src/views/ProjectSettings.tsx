import { Button, fill, Notice, PageHeader, Panel, Select, TextArea, TextField } from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { FolderSelect, tagIds, tagText } from "../dialogs/ProjectDialogs.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { LibraryView, Project } from "../lib/library.ts";
import { hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { languageCodes, useWords } from "../lib/words.ts";

export function ProjectSettings({ id }: { id: string }) {
  const { value, problem } = useRead(
    async (library) => ({ view: await library.read(), project: (await library.readProject(id)).project }),
    id,
  );
  return value ? <Form view={value.view} project={value.project} /> : <Reading problem={problem} />;
}

function Form({ view, project }: { view: LibraryView; project: Project }) {
  const text = useText();
  const t = text.project;
  const words = useWords();
  const { library, run } = useDesk();
  const [name, setName] = useState(project.name);
  const [folder, setFolder] = useState(project.folder);
  const [tags, setTags] = useState(tagText(project.tags, view.tags));
  const [language, setLanguage] = useState(project.language);
  const [description, setDescription] = useState(project.description);
  const [saved, setSaved] = useState(false);
  const edit =
    <T,>(set: (value: T) => void) =>
    (value: T) => {
      setSaved(false);
      set(value);
    };
  const save = async () => {
    const done = await run(async () => {
      const ids = await tagIds(library, tags, view.tags);
      await library.editProject(project.id, { name: name.trim(), folder, description, language, tags: ids });
      return true;
    });
    setSaved(done === true);
  };
  return (
    <>
      <PageHeader
        title={t.settings}
        description={fill(t.settingsHint, { name: project.name })}
        actions={
          <>
            <Button icon="chevron-left" href={hrefOf({ page: "project", project: project.id })}>
              {project.name}
            </Button>
            <Button variant="primary" disabled={!name.trim()} onClick={save}>
              {text.common.save}
            </Button>
          </>
        }
      />
      {saved && <Notice tone="positive" title={t.saved} />}
      <div className="thirds">
        <Panel title={t.identity}>
          <TextField
            label={text.common.name}
            value={name}
            maxLength={200}
            onChange={(event) => edit(setName)(event.target.value)}
          />
          <FolderSelect label={text.projects.folder} folders={view.folders} value={folder} onChange={edit(setFolder)} />
          <TextField
            label={text.projects.tags}
            hint={text.projects.tagsHint}
            value={tags}
            onChange={(event) => edit(setTags)(event.target.value)}
          />
          <Select
            label={t.language}
            value={language ?? ""}
            onChange={(event) => edit(setLanguage)(event.target.value || null)}
            options={[
              { value: "", label: t.noLanguage },
              ...languageCodes.map((code) => ({ value: code, label: words.language(code) })),
            ]}
          />
          <TextArea
            label={t.description}
            value={description}
            rows={4}
            onChange={(event) => edit(setDescription)(event.target.value)}
          />
        </Panel>
        <Panel title={t.originals}>
          <p className="quiet text-small">{t.originalsBody}</p>
        </Panel>
      </div>
      <Ready />
    </>
  );
}
