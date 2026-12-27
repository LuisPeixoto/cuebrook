import { ActionCard, Button, EmptyState, PageHeader, Panel, Picture } from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { NewProject } from "../dialogs/ProjectDialogs.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { ProjectSummary } from "../lib/library.ts";
import { go, hrefOf } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";
import { LeftRecordings } from "./Record.tsx";
import { Star } from "./Star.tsx";

export function Home() {
  const text = useText();
  const t = text.home;
  const { library, run } = useDesk();
  const { value, problem } = useRead((library) => library.read(), "library");
  const [creating, setCreating] = useState(false);
  if (!value) return <Reading problem={problem} />;

  const hour = new Date().getHours();
  const greeting = t.greetings[hour < 5 || hour >= 18 ? "evening" : hour < 12 ? "morning" : "afternoon"];
  const active = value.projects.filter((project) => project.shelf.shelf === "active");
  const favorites = active.filter((project) => project.favorite);
  const choose = async (folder: boolean) => {
    const title = folder ? text.importing.chooseFolder : text.importing.chooseFiles;
    if (await run(() => library.chooseMedia(folder, true, title))) go({ page: "import" });
  };
  const dialog = creating && <NewProject folders={value.folders} folder={null} onClose={() => setCreating(false)} />;
  if (!value.projects.length) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{greeting}</h1>
        <EmptyState
          title={t.emptyTitle}
          actions={
            <>
              <Button variant="primary" icon="plus" onClick={() => choose(false)}>
                {text.importing.chooseFiles}
              </Button>
              <Button icon="folder" onClick={() => choose(true)}>
                {text.importing.chooseFolder}
              </Button>
              <Button onClick={() => setCreating(true)}>{t.newProject}</Button>
            </>
          }
        >
          {t.emptyBody}
        </EmptyState>
        {dialog}
        <Ready />
      </div>
    );
  }
  return (
    <>
      <PageHeader
        title={greeting}
        description={t.description}
        actions={
          <>
            <Button icon="down" onClick={() => choose(false)}>
              {t.importMedia}
            </Button>
            <Button variant="primary" icon="plus" onClick={() => setCreating(true)}>
              {t.newProject}
            </Button>
          </>
        }
      />
      <LeftRecordings projects={active} />
      <div className="actions">
        <ActionCard
          icon="wave"
          title={text.transcribe.title}
          hint={text.tasks.emptyBody}
          href={hrefOf({ page: "transcribe" })}
        />
        <ActionCard icon="mic" title={text.live.title} hint={t.liveHint} href={hrefOf({ page: "live" })} />
        <ActionCard
          icon="captions"
          title={text.subtitles.title}
          hint={text.subtitles.description}
          href={hrefOf({ page: "subtitles" })}
        />
        <ActionCard icon="wave" title={text.record.title} hint={t.recordHint} href={hrefOf({ page: "record" })} />
        <ActionCard icon="film" title={t.importMedia} hint={t.importHint} onClick={() => choose(false)} />
        <ActionCard icon="down" title={t.importFolder} hint={t.importFolderHint} onClick={() => choose(true)} />
        <ActionCard icon="plus" title={t.newProject} hint={t.newProjectHint} onClick={() => setCreating(true)} />
      </div>
      <div className="with-side">
        <section className="stack" aria-labelledby="recent">
          <header className="line">
            <h2 id="recent" className="text-panel">
              {t.recent}
            </h2>
            <a href={hrefOf({ page: "projects" })}>{t.seeAll}</a>
          </header>
          {active.length ? (
            <ul className="project-cards">
              {active.slice(0, 6).map((project) => (
                <ProjectCard key={project.id} project={project} />
              ))}
            </ul>
          ) : (
            <p className="quiet">{text.projects.empty}</p>
          )}
        </section>
        <Panel title={t.favorites}>
          {favorites.length ? (
            <ul className="plain-list">
              {favorites.map((project) => (
                <li key={project.id}>
                  <a href={hrefOf({ page: "project", project: project.id })}>{project.name}</a>
                  <Changed project={project} />
                </li>
              ))}
            </ul>
          ) : (
            <p className="quiet">{t.noFavorites}</p>
          )}
        </Panel>
      </div>
      {dialog}
      <Ready />
    </>
  );
}

function Changed({ project }: { project: ProjectSummary }) {
  return <small className="quiet">{useWords().when(project.changed)}</small>;
}

export function ProjectCard({ project }: { project: ProjectSummary }) {
  const text = useText();
  const words = useWords();
  const cover = useRead((library) => library.readCover(project.id), project.id).value;
  return (
    <li className="project-card">
      <Picture src={cover} icon="folder" />
      <div>
        <div className="line">
          <a href={hrefOf({ page: "project", project: project.id })}>{project.name}</a>
          <Star project={project} />
        </div>
        <p className="quiet">{words.count(project.media, text.counts.media)}</p>
        <p className="line quiet">
          <small>{project.media > 0 && words.duration(project.duration)}</small>
          <small>{words.when(project.changed)}</small>
        </p>
      </div>
    </li>
  );
}
