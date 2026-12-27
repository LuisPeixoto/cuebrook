import {
  AppShell,
  Button,
  IconButton,
  Loading,
  Notice,
  SearchButton,
  Select,
  StepTabs,
  useUiText,
  RecordingBadge,
} from "@cuebrook/ui";
import { lazy, Suspense, useEffect, useState, type ReactNode } from "react";
import { backend } from "./lib/backend.ts";
import { Foot, SettingsProvider, useKeyNames, useKeys } from "./lib/desk-settings.tsx";
import { TextProvider, useText } from "./lib/i18n/index.tsx";
import {
  problemOf,
  type Library,
  type LibraryState,
  type Media,
  type Problem as LibraryProblem,
} from "./lib/library.ts";
import { modelOf } from "./lib/plugins.ts";
import { go, hrefOf, parseRoute, useAddress, type Route, type Step } from "./lib/router.ts";
import { useShortcuts } from "./lib/shortcuts.ts";
import { applySettings, readSettings, type Settings } from "./lib/settings.ts";
import { LibraryProvider, useDesk, useLibraryEvent, useRead } from "./lib/use-library.tsx";
import { Glossaries } from "./views/Glossaries.tsx";
import { Backup } from "./views/Backup.tsx";
import { LibraryPage } from "./views/Library.tsx";
import { SearchAll } from "./views/SearchAll.tsx";
import { CaptionCheck } from "./views/media/CaptionCheck.tsx";
import { Captions } from "./views/media/Captions.tsx";
import { CaptionStyle } from "./views/media/CaptionStyle.tsx";
import { Changes } from "./views/media/Changes.tsx";
import { Export } from "./views/media/Export.tsx";
import { Find } from "./views/media/Find.tsx";
import { useRecording } from "./lib/recording.ts";
import { Floating } from "./views/Floating.tsx";
import { Closing, Live } from "./views/Live.tsx";
import { LiveEnd } from "./views/LiveEnd.tsx";
import { Record } from "./views/Record.tsx";
import { Audio } from "./views/media/Audio.tsx";
import { Dubbing } from "./views/media/Dubbing.tsx";
import { Analysis } from "./views/media/Analysis.tsx";
import { Context } from "./views/media/Context.tsx";
import { Review } from "./views/media/Review.tsx";
import { Results } from "./views/media/Results.tsx";
import { Speakers } from "./views/media/Speakers.tsx";
import { Compare } from "./views/media/Compare.tsx";
import { Video } from "./views/media/Video.tsx";
import { TranscriptEditor, TranslationEditor } from "./views/media/Editor.tsx";
import { Languages } from "./views/media/Languages.tsx";
import { NewTranslation } from "./views/media/NewTranslation.tsx";
import { OpenSubtitles } from "./views/OpenSubtitles.tsx";
import { History } from "./views/History.tsx";
import { Home } from "./views/Home.tsx";
import { Benchmark } from "./views/Benchmark.tsx";
import { ModelDetails } from "./views/ModelDetails.tsx";
import { Models } from "./views/Models.tsx";
import { NewTranscription } from "./views/NewTranscription.tsx";
import { Tasks } from "./views/Tasks.tsx";
import { Closed } from "./dialogs/PasswordDialogs.tsx";
import { useLock } from "./lib/use-lock.ts";
import { Welcome } from "./views/Welcome.tsx";
import { Transcript } from "./views/Transcript.tsx";
import { Import } from "./views/Import.tsx";
import { Project } from "./views/Project.tsx";
import { Notices, useNotices } from "./views/Notices.tsx";
import { Plugins } from "./views/Plugins.tsx";
import { Providers } from "./views/Providers.tsx";
import { Projects } from "./views/Projects.tsx";
import { ProjectSettings } from "./views/ProjectSettings.tsx";
import { SettingsPages } from "./views/Settings.tsx";
import { Trouble } from "./views/Trouble.tsx";

const Components = lazy(() => import("./views/Components.tsx"));

type Problem = { kind: "load" | "save"; detail: string };

export function App(props: { initial: Settings; problem?: string; library: Library }) {
  const route = parseRoute(useAddress());
  const { query } = route;
  const [saved, setSaved] = useState(props.initial);
  const [trouble, setTrouble] = useState<Problem | undefined>(
    props.problem ? { kind: "load", detail: props.problem } : undefined,
  );
  // The address can carry choices of its own, so the checks see a view in any state without touching what was saved.
  const settings = query.size ? readSettings({ ...saved, ...Object.fromEntries(query) }) : saved;
  const { theme, text, contrast, motion, language } = settings;

  useEffect(() => {
    const system = matchMedia("(prefers-color-scheme: dark)");
    const apply = () =>
      applySettings({ theme, text, contrast, motion, language }, document.documentElement, system.matches);
    apply();
    system.addEventListener("change", apply);
    return () => system.removeEventListener("change", apply);
  }, [theme, text, contrast, motion, language]);

  // Without the right title bar the app still works, so a system that refuses is only noted.
  useEffect(() => void backend.setWindowTheme(theme).catch(console.error), [theme]);

  // The core starts with the door open and nothing goes through it by itself, so there is no moment of doubt.
  const { offline } = saved;
  const { library } = props;
  useEffect(() => void library.setOffline(offline === "yes").catch(console.error), [library, offline]);

  const change = (part: Partial<Settings>) => {
    const next = { ...saved, ...part };
    setSaved(next);
    backend.saveSettings(next).then(
      () => setTrouble(undefined),
      (error) => setTrouble({ kind: "save", detail: String(error) }),
    );
  };
  const open = route.page === "project" ? route.project : undefined;
  useEffect(() => {
    if (open && open !== saved.lastProject) change({ lastProject: open });
    // Only another project is a reason to write.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  return (
    <TextProvider language={language} stretched={query.has("stretch")}>
      <SettingsProvider settings={settings} change={change}>
        <LibraryProvider library={props.library}>
          {route.page === "floating" ? (
            <Floating />
          ) : route.page === "welcome" ? (
            <Welcome settings={settings} onChange={change} />
          ) : (
            <Frame route={route} settings={settings}>
              {trouble && <SettingsTrouble trouble={trouble} onClose={() => setTrouble(undefined)} />}
              <Failure />
              <Page route={route} settings={settings} onChange={change} />
            </Frame>
          )}
        </LibraryProvider>
      </SettingsProvider>
    </TextProvider>
  );
}

function Page(props: { route: Route; settings: Settings; onChange: (part: Partial<Settings>) => void }) {
  const { route, settings, onChange } = props;
  const state = useRead((library) => library.state(), "state");
  const vaults = useRead((library) => library.read(), "library").value?.vaults;
  const project = "project" in route ? route.project : undefined;
  const vault = vaults?.find((one) => one.project === project && one.closed !== null);
  useLock(settings.lockAfter);
  if (route.page === "settings") {
    return (
      <SettingsPages section={route.section} query={route.query} settings={settings} onChange={onChange}>
        <Suspense>
          <Components />
        </Suspense>
      </SettingsPages>
    );
  }
  if (state.problem) return <Trouble state={withProblem(state.problem)} onAgain={state.again} />;
  if (!state.value) return null;
  if (state.value.problem) return <Trouble state={state.value} onAgain={state.again} />;
  return (
    <>
      {!state.value.hasTools && <NoTools />}
      {route.page === "home" && <Home />}
      {route.page === "models" && <Models settings={settings} onChange={onChange} />}
      {route.page === "benchmark" && <Benchmark />}
      {route.page === "model" && (
        <ModelDetails key={route.model} id={route.model} settings={settings} onChange={onChange} />
      )}
      {route.page === "providers" && <Providers />}
      {route.page === "plugins" && (
        <Plugins key={route.query.get("tab")} discover={route.query.get("tab") === "discover"} />
      )}
      {route.page === "record" && <Record settings={settings} />}
      {route.page === "live" && <Live settings={settings} />}
      {route.page === "live-end" && <LiveEnd key={route.media} media={route.media} />}
      {route.page === "history" && <History />}
      {route.page === "glossaries" && <Glossaries key={route.query.toString()} query={route.query} />}
      {route.page === "subtitles" && <OpenSubtitles />}
      {route.page === "translate" && <NewTranslation key={route.media} media={route.media} />}
      {route.page === "media" && route.step === "translation" && (
        <TranslationEditor key={`${route.media} ${route.query.get("at")}`} media={route.media} query={route.query} />
      )}
      {route.page === "media" && route.step === "transcript" && (
        <TranscriptEditor key={`${route.media} ${route.query.get("at")}`} media={route.media} query={route.query} />
      )}
      {route.page === "media" && route.step === "languages" && <Languages key={route.media} media={route.media} />}
      {route.page === "media" && route.step === "compare" && (
        <Compare key={route.media} media={route.media} query={route.query} />
      )}
      {route.page === "media" && route.step === "results" && <Results key={route.media} media={route.media} />}
      {route.page === "media" && route.step === "audio" && <Audio key={route.media} media={route.media} />}
      {route.page === "media" && route.step === "speakers" && <Speakers key={route.media} media={route.media} />}
      {route.page === "media" && route.step === "find" && (
        <Find key={`${route.media} ${route.query.get("q")}`} media={route.media} query={route.query} />
      )}
      {route.page === "media" && route.step === "changes" && (
        <Changes key={route.media} media={route.media} query={route.query} />
      )}
      {route.page === "media" && route.step === "export" && <Export key={route.media} media={route.media} />}
      {route.page === "media" && route.step === "captions" && (
        <Captions key={`${route.media} ${route.query.get("at")}`} media={route.media} query={route.query} />
      )}
      {route.page === "media" && route.step === "style" && (
        <CaptionStyle key={route.media} media={route.media} query={route.query} />
      )}
      {route.page === "media" && route.step === "check" && (
        <CaptionCheck key={route.media} media={route.media} query={route.query} />
      )}
      {route.page === "media" && route.step === "video" && <Video key={route.media} media={route.media} />}
      {route.page === "media" && route.step === "dubbing" && (
        <Dubbing key={route.media} media={route.media} query={route.query} />
      )}
      {route.page === "media" && route.step === "analysis" && (
        <Analysis key={route.media} media={route.media} query={route.query} />
      )}
      {route.page === "media" && route.step === "review" && (
        <Review key={route.media} media={route.media} query={route.query} />
      )}
      {route.page === "media" && route.step === "context" && <Context key={route.media} media={route.media} />}
      {route.page === "library" && <LibraryPage query={route.query} />}
      {route.page === "backup" && <Backup query={route.query} />}
      {route.page === "notices" && <Notices settings={settings} onChange={onChange} />}
      {route.page === "tasks" && <Tasks />}
      {route.page === "transcribe" && <NewTranscription query={route.query} settings={settings} />}
      {route.page === "task" && <Transcript key={route.task} id={route.task} />}
      {route.page === "projects" && <Projects query={route.query} />}
      {route.page === "import" && <Import key={route.project} project={route.project} />}
      {vault && <Closed vault={vault} />}
      {!vault && route.page === "project" && <Project key={route.project} id={route.project} query={route.query} />}
      {!vault && route.page === "project-settings" && <ProjectSettings key={route.project} id={route.project} />}
    </>
  );
}
const withProblem = (problem: LibraryProblem): LibraryState => ({ problem, hasTools: true, backups: 0 });

/** Tells the checks that the view of this address is on screen, with what it had to read. */
export function Ready() {
  const address = useAddress();
  useEffect(() => {
    document.documentElement.dataset.ready = address;
  }, [address]);
  return null;
}

/** Content that is still being read. A fast answer shows nothing, so the screen does not blink. */
export function Reading({ problem }: { problem?: LibraryProblem }) {
  const text = useText();
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setSlow(true), 500);
    return () => clearTimeout(timer);
  }, []);
  if (problem) {
    return (
      <>
        <Notice
          tone="negative"
          title={text.failures.title}
          actions={<Button onClick={() => go({ page: "projects" })}>{text.nav.projects}</Button>}
        >
          {sentenceOf(problem, text.failures)}
        </Notice>
        <Ready />
      </>
    );
  }
  return slow ? <Loading label={text.common.loading} lines={5} /> : null;
}

/** The sentence of a problem. A code that is not in the catalogue is an unexpected one. */
export function sentenceOf(problem: LibraryProblem, failures: Record<string, string>): string {
  const code = problem.code === "refused" ? String(problem.detail) : problem.code;
  return failures[code] ?? failures.unexpected;
}

export function Failure() {
  const text = useText();
  const { problem, clear } = useDesk();
  if (!problem) return null;
  return (
    <Notice
      tone="negative"
      title={text.failures.title}
      actions={<Button onClick={clear}>{text.problems.close}</Button>}
    >
      {sentenceOf(problem, text.failures)}
    </Notice>
  );
}

function NoTools() {
  const text = useText().trouble;
  return (
    <Notice tone="negative" title={text.noTools}>
      {text.noToolsBody}
    </Notice>
  );
}

function SettingsTrouble({ trouble, onClose }: { trouble: Problem; onClose: () => void }) {
  const text = useText().problems;
  return (
    <Notice tone="warning" title={text[trouble.kind]} actions={<Button onClick={onClose}>{text.close}</Button>}>
      {trouble.kind === "load" ? text.loadHint : text.saveHint} {trouble.detail}
    </Notice>
  );
}

function Frame({ route, settings, children }: { route: Route; settings: Settings; children: ReactNode }) {
  const text = useText();
  const kit = useUiText();
  const [over, setOver] = useState(false);
  const [searching, setSearching] = useState(false);
  const [foot, setFoot] = useState<HTMLElement | null>(null);
  const keyNames = useKeyNames();
  const { run, live } = useDesk();
  const tasks = useRead((library) => library.readTasks(), "tasks", "tasks").value;
  // Which service has the sound now. It is always on screen while it happens.
  const services = useRead((library) => library.readProviders(), "providers").value;
  const outside = tasks?.find((task) => task.state === "running" && task.service)?.service;
  const plugins = useRead((library) => library.readPlugins(), "plugins", "models").value;
  const away = plugins?.find(
    (one) =>
      one.needs.includes("internet") && tasks?.some((task) => task.state === "running" && task.model === modelOf(one)),
  );
  const sending = outside ? services?.find((one) => one.id === outside)?.name || text.providers.compatible : away?.name;
  const fresh = useNotices(tasks, settings);
  const busy = tasks?.filter((task) => task.state === "running" || task.state === "waiting").length;
  const recording = useRecording();
  // A recording never lets the computer sleep, whatever was chosen for the tasks.
  const working = !!recording || (!!tasks?.some((task) => task.state === "running") && settings.awake === "yes");
  const { library: core } = useDesk();
  useEffect(() => void core.keepAwake(working).catch(() => {}), [core, working]);
  const active = {
    home: "home",
    models: "models",
    model: "models",
    benchmark: "models",
    providers: "providers",
    plugins: "plugins",
    record: "home",
    live: "live",
    "live-end": "live",
    tasks: "tasks",
    task: "tasks",
    history: "history",
    notices: "home",
    glossaries: "glossaries",
    library: "library",
    backup: "projects",
    subtitles: "home",
    settings: "settings",
  }[route.page as string];
  const media = "media" in route ? route.media : undefined;
  const file = useRead(async (library) => (media ? library.readMedia(media) : null), `file ${media}`, "library").value;
  const project = "project" in route ? route.project : (file?.project ?? undefined);
  const library = useRead((library) => library.read(), "library").value;
  useLibraryEvent((event) => {
    if (event.kind === "over") setOver(event.over);
    if (event.kind !== "drop") return;
    if (event.problem) void run(() => Promise.reject(problemOf(event.problem)));
    else go({ page: "import", project });
  });
  const one = library?.projects.find((item) => item.id === project);
  const folder = library?.folders.find((item) => item.id === one?.folder)?.name ?? text.nav.projects;
  const where = {
    home: () => text.nav.home,
    projects: () => text.nav.projects,
    welcome: () => text.nav.home,
    models: () => text.nav.models,
    model: () => text.nav.models,
    benchmark: () => `${text.nav.models} / ${text.sections.performance}`,
    providers: () => text.nav.providers,
    plugins: () => text.nav.plugins,
    record: () => text.record.title,
    live: () => text.nav.live,
    "live-end": () => (file ? `${text.nav.live} / ${file.name}` : text.nav.live),
    floating: () => text.nav.live,
    history: () => text.nav.history,
    notices: () => text.notices.title,
    tasks: () => text.nav.tasks,
    transcribe: () => text.transcribe.title,
    task: () => text.nav.tasks,
    glossaries: () => text.nav.glossaries,
    library: () => text.nav.library,
    backup: () => `${text.nav.projects} / ${text.nav.backup}`,
    subtitles: () => text.subtitles.title,
    translate: () => (one ? `${folder} / ${one.name}` : text.translation.new),
    media: () => (one ? `${folder} / ${one.name}` : text.nav.projects),
    import: () => (one ? `${folder} / ${one.name}` : text.importing.title),
    project: () => (one ? `${folder} / ${one.name}` : text.nav.projects),
    "project-settings": () => (one ? `${folder} / ${one.name}` : text.nav.projects),
    settings: () => `${text.nav.settings} / ${text.sections[route.page === "settings" ? route.section : "general"]}`,
  }[route.page]();
  useShortcuts(useKeys(), {
    search: () => setSearching(true),
    transcribe: () => go({ page: "transcribe" }, project ? { project } : {}),
    tasks: () => go({ page: "tasks" }),
    ...(media ? { export: () => go({ page: "media", media, step: "export" }) } : {}),
  });
  return (
    <AppShell
      nav={[
        { id: "home", label: text.nav.home, icon: "home", href: hrefOf({ page: "home" }) },
        { id: "projects", label: text.nav.projects, icon: "folder", href: hrefOf({ page: "projects" }) },
        { id: "live", label: text.nav.live, icon: "mic", href: hrefOf({ page: "live" }) },
        { id: "library", label: text.nav.library, icon: "book", href: hrefOf({ page: "library" }) },
        { id: "glossaries", label: text.nav.glossaries, icon: "tag", href: hrefOf({ page: "glossaries" }) },
        { id: "models", label: text.nav.models, icon: "cube", href: hrefOf({ page: "models" }) },
        { id: "providers", label: text.nav.providers, icon: "key", href: hrefOf({ page: "providers" }) },
        { id: "tasks", label: text.nav.tasks, icon: "list", href: hrefOf({ page: "tasks" }), badge: busy },
        { id: "history", label: text.nav.history, icon: "clock", href: hrefOf({ page: "history" }) },
        { id: "plugins", label: text.nav.plugins, icon: "plug", href: hrefOf({ page: "plugins" }) },
        {
          id: "settings",
          label: text.nav.settings,
          icon: "gear",
          href: hrefOf({ page: "settings", section: "general" }),
        },
      ]}
      active={active ?? "projects"}
      tools={
        <>
          {recording && !["live", "record"].includes(route.page) && (
            <RecordingBadge
              label={recording.beat.paused ? text.record.paused : text.record.recording}
              time={recording.beat.at}
              paused={recording.beat.paused}
              href={hrefOf({ page: recording.live ? "live" : "record" })}
            />
          )}
          <SearchButton label={text.search.label} keys={keyNames("search")} onClick={() => setSearching(true)} />
          <IconButton
            icon="bell"
            label={text.notices.title}
            count={fresh || undefined}
            onClick={() => go({ page: "notices" })}
          />
        </>
      }
      external={sending || undefined}
      connected={Object.keys(live.models).length ? text.models.connected : undefined}
      compact={project !== undefined || (media !== undefined && route.page !== "live-end")}
      location={where}
      tabs={
        file &&
        route.page !== "live-end" && <Steps media={file} step={route.page === "media" ? route.step : "translation"} />
      }
      footer={<div ref={setFoot} />}
    >
      <Foot value={foot}>{children}</Foot>
      <Closing />
      {searching && <SearchAll media={media} onClose={() => setSearching(false)} />}
      {over && route.page !== "import" && (
        <div className="over" aria-hidden="true">
          <strong>{kit.dropToAdd}</strong>
        </div>
      )}
    </AppShell>
  );
}

/** The steps of a file, and the choice of another file of the same project. */
function Steps({ media, step }: { media: Media & { project: string }; step: Step }) {
  const text = useText();
  const others = useRead((library) => library.readProject(media.project), media.project).value?.media ?? [];
  const tab = (id: Step) => ({ id, label: text.steps[id], href: hrefOf({ page: "media", media: media.id, step: id }) });
  return (
    <StepTabs
      label={text.steps.label}
      active={
        {
          compare: "translation",
          results: "transcript",
          find: "transcript",
          changes: "transcript",
          style: "captions",
          check: "captions",
          review: "analysis",
          context: "analysis",
        }[step as string] ?? step
      }
      tabs={[
        {
          id: "media",
          label: text.steps.media,
          href: hrefOf({ page: "project", project: media.project }, { media: media.id }),
        },
        ...(media.chosen ? [tab("audio")] : []),
        tab("transcript"),
        tab("speakers"),
        tab("translation"),
        tab("languages"),
        tab("captions"),
        ...(media.probe.video ? [tab("video")] : []),
        ...(media.chosen ? [tab("dubbing")] : []),
        tab("analysis"),
        tab("export"),
      ]}
    >
      <Select
        label={text.steps.file}
        hideLabel
        value={media.id}
        onChange={(event) => go({ page: "media", media: event.target.value, step })}
        options={(others.length ? others : [media]).map((one) => ({ value: one.id, label: one.name }))}
      />
    </StepTabs>
  );
}
