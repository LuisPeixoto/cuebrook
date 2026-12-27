import {
  Button,
  Chip,
  DataTable,
  EmptyState,
  fill,
  formatTime,
  KeyValues,
  PageHeader,
  Panel,
  RadioCards,
  readingSpeed,
  Select,
} from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import type { OpenedSubtitles, SubtitleFormat } from "../lib/library.ts";
import { go } from "../lib/router.ts";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { languageCodes, useWords } from "../lib/words.ts";

const formats = ["srt", "vtt", "ass", "ssa", "sbv", "txt", "csv", "json"] as const;
const SHOWN = 100;
/** Under this, nobody reads a subtitle. The rules of each project come with the subtitle editor. */
const SHORTEST = 830;
const FASTEST = 17;

export function OpenSubtitles() {
  const text = useText();
  const t = text.subtitles;
  const { library, run } = useDesk();
  const { value, problem, again } = useRead(
    async (library) => ({ opened: await library.openedSubtitles(), view: await library.read() }),
    "opened",
  );
  if (!value) return <Reading problem={problem} />;
  const choose = async () => {
    if (await run(() => library.openSubtitles(t.choose))) again();
  };
  if (!value.opened) {
    return (
      <div className="alone">
        <h1 className="cb-hidden">{t.title}</h1>
        <EmptyState
          title={t.title}
          actions={
            <Button variant="primary" icon="folder" onClick={choose}>
              {t.choose}
            </Button>
          }
        >
          {t.description}
        </EmptyState>
        <Ready />
      </div>
    );
  }
  const projects = value.view.projects.filter((one) => one.shelf.shelf === "active");
  return <Opened key={value.opened.name} opened={value.opened} projects={projects} onOther={choose} />;
}

function Opened(props: { opened: OpenedSubtitles; projects: { id: string; name: string }[]; onOther: () => void }) {
  const { opened, projects, onOther } = props;
  const text = useText();
  const t = text.subtitles;
  const words = useWords();
  const { library, run } = useDesk();
  const [what, setWhat] = useState<"translate" | "review" | "convert">("translate");
  const [language, setLanguage] = useState(opened.language ?? "");
  const [project, setProject] = useState(projects[0]?.id ?? "");
  const [file, setFile] = useState("");
  const [format, setFormat] = useState<SubtitleFormat>("vtt");
  const [saved, setSaved] = useState(false);
  const media = useRead(async (library) => (project ? (await library.readProject(project)).media : []), project).value;
  const { cues } = opened;
  const short = cues.filter((cue) => cue.to - cue.from < SHORTEST).length;
  const over = cues.filter((cue, at) => at > 0 && cue.from < cues[at - 1].to).length;
  const fast = cues.filter((cue) => readingSpeed(cue.text, cue.to - cue.from) > FASTEST).length;
  const goOn = () =>
    run(async () => {
      if (what === "convert") {
        setSaved(await library.convertSubtitles(format, t.save));
        return;
      }
      const kept = await library.keepSubtitles(project, file || null, language);
      if (what === "translate") go({ page: "translate", media: kept.media });
      else go({ page: "media", media: kept.media, step: "transcript" });
    });
  return (
    <>
      <PageHeader title={t.title} description={t.description} />
      <div className="with-side">
        <div className="stack">
          <Panel title={opened.name}>
            <KeyValues
              items={[
                { label: text.task.format, value: `${t.formats[opened.format]}, ${opened.encoding}` },
                { label: t.count, value: words.number(cues.length) },
                {
                  label: t.language,
                  value: opened.language ? words.language(opened.language) : text.task.unknownLanguage,
                },
                { label: text.transcribe.duration, value: formatTime(cues[cues.length - 1].to, true) },
              ]}
            />
            <DataTable
              caption={opened.name}
              dense
              minWidth={620}
              rows={cues.slice(0, SHOWN).map((cue, index) => ({ ...cue, index }))}
              rowKey={(cue) => String(cue.index)}
              columns={[
                { id: "n", label: t.number, width: 10, render: (cue) => words.number(cue.index + 1) },
                { id: "from", label: t.from, width: 20, render: (cue) => formatTime(cue.from, true) },
                { id: "to", label: t.to, width: 20, render: (cue) => formatTime(cue.to, true) },
                {
                  id: "text",
                  label: t.text,
                  width: 50,
                  render: (cue) => (
                    <span lang={language || undefined} dir="auto">
                      {cue.text} {cue.to - cue.from < SHORTEST && <Chip tone="warning">{t.short}</Chip>}
                    </span>
                  ),
                },
              ]}
            />
            {cues.length > SHOWN && (
              <p className="quiet text-small">{fill(t.more, { count: words.number(cues.length - SHOWN) })}</p>
            )}
            <p className="quiet text-small">{t.times}</p>
          </Panel>
          <Panel title={t.check}>
            <div className="chips">
              {short > 0 && <Chip tone="warning">{words.count(short, t.shorts)}</Chip>}
              {over > 0 && <Chip tone="negative">{words.count(over, t.overs)}</Chip>}
              {fast > 0 && <Chip tone="warning">{fill(t.fasts, { count: fast, limit: FASTEST })}</Chip>}
              {opened.skipped > 0 && <Chip tone="negative">{words.count(opened.skipped, t.skipped)}</Chip>}
              {!short && !over && !fast && !opened.skipped && <Chip tone="positive">{t.fine}</Chip>}
            </div>
          </Panel>
        </div>
        <div className="stack">
          <Panel title={t.what}>
            <RadioCards
              label={t.what}
              hideLabel
              value={what}
              onChange={(value) => setWhat(value as typeof what)}
              options={(["translate", "review", "convert"] as const).map((value) => ({ value, label: t.whats[value] }))}
            />
          </Panel>
          {what === "convert" ? (
            <Panel title={t.whats.convert}>
              <Select
                label={text.task.format}
                value={format}
                onChange={(event) => setFormat(event.target.value as SubtitleFormat)}
                options={formats.map((value) => ({ value, label: t.formats[value] }))}
              />
            </Panel>
          ) : (
            <Panel title={t.link}>
              <Select
                label={t.language}
                value={language}
                onChange={(event) => setLanguage(event.target.value)}
                options={[
                  { value: "", label: t.chooseLanguage },
                  ...[...new Set([...(opened.language ? [opened.language] : []), ...languageCodes])].map((code) => ({
                    value: code,
                    label: words.language(code),
                  })),
                ]}
              />
              <Select
                label={text.transcribe.project}
                value={project}
                onChange={(event) => (setProject(event.target.value), setFile(""))}
                options={[
                  { value: "", label: text.transcribe.noProject },
                  ...projects.map((one) => ({ value: one.id, label: one.name })),
                ]}
              />
              <Select
                label={t.media}
                hint={t.linkHint}
                value={file}
                onChange={(event) => setFile(event.target.value)}
                options={[
                  { value: "", label: t.alone },
                  ...(media ?? []).map((one) => ({ value: one.id, label: one.name })),
                ]}
              />
            </Panel>
          )}
          <Button variant="primary" full disabled={what !== "convert" && (!language || !project)} onClick={goOn}>
            {t.goOn[what]}
          </Button>
          <Button full onClick={onOther}>
            {t.other}
          </Button>
          <p role="status" className="quiet text-small">
            {saved && text.task.exported}
          </p>
        </div>
      </div>
      <Ready />
    </>
  );
}
