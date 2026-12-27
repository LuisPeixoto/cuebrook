import { Button, fill, KeyValues, Notice, PageHeader, Panel, Select, TextArea, TextField, Toggle } from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { FolderSelect, tagIds, tagText } from "../dialogs/ProjectDialogs.tsx";
import { ChangePassword, ProtectProject, UnprotectProject } from "../dialogs/PasswordDialogs.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { Choices, Glossary, LibraryView, Project } from "../lib/library.ts";
import { go, hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { languageCodes, useWords } from "../lib/words.ts";

export function ProjectSettings({ id }: { id: string }) {
  const { value, problem } = useRead(
    async (library) => ({
      view: await library.read(),
      project: (await library.readProject(id)).project,
      choices: await library.readChoices(id),
      glossaries: await library.readGlossaries(),
    }),
    id,
  );
  return value ? <Form {...value} /> : <Reading problem={problem} />;
}

function Form(props: { view: LibraryView; project: Project; choices: Choices; glossaries: Glossary[] }) {
  const { view, project, choices } = props;
  const text = useText();
  const t = text.project;
  const words = useWords();
  const { library, run } = useDesk();
  const [name, setName] = useState(project.name);
  const [folder, setFolder] = useState(project.folder);
  const [tags, setTags] = useState(tagText(project.tags, view.tags));
  const [language, setLanguage] = useState(project.language);
  const [description, setDescription] = useState(project.description);
  const [expected, setExpected] = useState(choices.expected ?? "");
  const [saved, setSaved] = useState(false);
  const [asked, setAsked] = useState<"protect" | "unprotect" | "change" | null>(null);
  const hasPassword = view.vaults.some((one) => one.project === project.id);
  const vault = { project: project.id, name: project.name, onClose: () => setAsked(null) };
  const used = props.glossaries.filter((one) => !one.projects.length || one.projects.includes(project.id));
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
      await library.setChoices(project.id, { ...choices, expected: expected.trim() });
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
        <Panel title={t.vocabulary} actions={<a href={hrefOf({ page: "glossaries" })}>{t.openGlossaries}</a>}>
          <strong>{t.usedGlossaries}</strong>
          {used.length ? (
            <KeyValues
              items={used.map((one) => ({ label: one.name, value: words.count(one.terms.length, text.counts.terms) }))}
            />
          ) : (
            <p className="quiet">{text.translate.noGlossary}</p>
          )}
          <TextArea
            label={t.expected}
            rows={3}
            value={expected}
            maxLength={600}
            onChange={(event) => edit(setExpected)(event.target.value)}
          />
          <p className="quiet text-small">{t.vocabularyHint}</p>
        </Panel>
        <Panel title={t.privacy}>
          <Toggle
            label={text.vault.encrypt}
            hint={text.vault.encryptHint}
            checked={hasPassword}
            onChange={(on) => setAsked(on ? "protect" : "unprotect")}
          />
          {hasPassword && (
            <div className="cb-row">
              <Button
                icon="lock"
                onClick={() =>
                  run(async () => {
                    await library.closeProject(project.id);
                    go({ page: "projects" });
                  })
                }
              >
                {text.vault.closeNow}
              </Button>
              <Button onClick={() => setAsked("change")}>{text.vault.change}</Button>
            </div>
          )}
          <p className="quiet text-small">{text.vault.what}</p>
        </Panel>
        <Panel title={t.originals}>
          <p className="quiet text-small">{t.originalsBody}</p>
        </Panel>
      </div>
      {asked === "protect" && <ProtectProject {...vault} />}
      {asked === "unprotect" && <UnprotectProject {...vault} />}
      {asked === "change" && <ChangePassword project={project.id} onClose={vault.onClose} />}
      <Ready />
    </>
  );
}
