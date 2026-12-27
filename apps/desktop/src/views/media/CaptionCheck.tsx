import { Button, Chip, DataTable, EmptyState, fill, formatTime, PageHeader, Panel, RadioCards } from "@cuebrook/ui";
import { useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { CaptionView, Fault, Media, Warning } from "../../lib/library.ts";
import { hrefOf } from "../../lib/router.ts";
import { useSound } from "../../lib/sound.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { NoCaptions, useCaptions } from "./Captions.tsx";

/** The cards of the top, and what each one counts. */
const cards = {
  fast: ["fast"],
  line: ["line", "lines"],
  time: ["short", "long"],
  gap: ["gap"],
  overlap: ["overlap"],
} as const;
const serious: Fault[] = ["fast", "overlap"];

/** What a careful reader would complain about, and a way to solve each thing. */
export function CaptionCheck({ media, query }: { media: string; query: URLSearchParams }) {
  const { states, file, view, problem } = useCaptions(media, query.get("language"));
  if (states && !states.length) return <NoCaptions media={media} />;
  if (!view || !file) return <Reading problem={problem} />;
  return <Page key={view.layer.id} file={file} view={view} />;
}

function Page({ file, view }: { file: Media; view: CaptionView }) {
  const text = useText();
  const t = text.check;
  const words = useWords();
  const { library, run } = useDesk();
  const { rules, warnings, cues, layer } = view;
  const [chosen, setChosen] = useState<string | null>(null);
  const [said, setSaid] = useState("");
  const keyOf = (one: Warning) => `${one.id} ${one.fault}`;
  const warning = warnings.find((one) => keyOf(one) === chosen) ?? warnings[0];
  const simple = warnings.filter((one) => one.simple);
  const numberOf = (id: string) => cues.findIndex((one) => one.id === id) + 1;
  const cueOf = (id: string) => cues.find((one) => one.id === id)!;
  const seconds = (value: number) => fill(text.captions.seconds, { count: words.number(value / 1000, 2) });
  const valueOf = ({ fault, value }: Warning) =>
    ({
      fast: () => fill(text.captions.perSecond, { count: value }),
      line: () => fill(t.letters, { count: value }),
      lines: () => words.count(value, text.captions.lineCount),
      short: () => seconds(value),
      long: () => seconds(value),
      gap: () => fill(text.captions.milliseconds, { count: value }),
      overlap: () => fill(text.captions.milliseconds, { count: value }),
    })[fault]();
  const limits = {
    fast: fill(t.limits.fast, { count: rules.speed }),
    line: fill(t.limits.line, { count: rules.line, lines: rules.lines }),
    time: fill(t.limits.time, {
      from: words.number(rules.shortest / 1000, 1),
      to: words.number(rules.longest / 1000, 1),
    }),
    gap: fill(t.limits.gap, { count: rules.gap }),
    overlap: t.limits.overlap,
  };
  const back = (
    <Button href={hrefOf({ page: "media", media: file.id, step: "captions" }, { language: layer.language })}>
      {text.style.back}
    </Button>
  );
  return (
    <>
      <PageHeader
        title={t.title}
        description={fill(t.description, {
          cues: words.count(cues.length, t.cues),
          language: words.language(layer.language),
          warnings: words.count(warnings.length, t.warnings),
        })}
        actions={
          <>
            <span role="status" className="quiet text-small">
              {said}
            </span>
            {back}
            <Button
              variant="primary"
              disabled={!simple.length}
              onClick={async () => {
                const count = await run(() => library.fixCaptions(layer.id, []));
                if (count !== undefined) setSaid(words.count(count, text.captions.fixed));
              }}
            >
              {simple.length ? words.count(simple.length, t.fixSimple) : t.nothingSimple}
            </Button>
          </>
        }
      />
      <div className="health">
        {(Object.keys(cards) as (keyof typeof cards)[]).map((card) => {
          const count = warnings.filter((one) => (cards[card] as readonly Fault[]).includes(one.fault)).length;
          const tone = !count ? "none" : serious.includes(card as Fault) ? "serious" : "light";
          return (
            <div key={card} className="count" data-tone={tone}>
              <span>{t.cards[card]}</span>
              <strong className="text-display">{words.number(count)}</strong>
              <small>{limits[card]}</small>
            </div>
          );
        })}
      </div>
      {!warnings.length ? (
        <div className="alone">
          <EmptyState title={t.none}>{t.noneBody}</EmptyState>
        </div>
      ) : (
        <div className="with-side">
          <Panel title={t.list}>
            <DataTable
              caption={t.list}
              rows={warnings.slice(0, 300)}
              rowKey={keyOf}
              minWidth={700}
              selected={warning && keyOf(warning)}
              onSelect={setChosen}
              columns={[
                { id: "number", label: t.number, width: 9, render: (one) => words.number(numberOf(one.id)) },
                { id: "time", label: text.editor.time, width: 15, render: (one) => formatTime(cueOf(one.id).from) },
                {
                  id: "fault",
                  label: t.problem,
                  width: 20,
                  render: (one) => (
                    <Chip tone={serious.includes(one.fault) ? "negative" : "warning"}>{t.faults[one.fault]}</Chip>
                  ),
                },
                { id: "value", label: t.value, width: 18, render: valueOf },
                { id: "text", label: t.cue, width: 38, render: (one) => cueOf(one.id).text },
              ]}
            />
          </Panel>
          {warning && (
            <Solve key={keyOf(warning)} file={file} view={view} warning={warning} number={numberOf(warning.id)} />
          )}
        </div>
      )}
      <Ready />
    </>
  );
}

function Solve(props: { file: Media; view: CaptionView; warning: Warning; number: number }) {
  const { file, view, warning, number } = props;
  const text = useText();
  const t = text.check;
  const words = useWords();
  const { library, run } = useDesk();
  const cue = view.cues.find((one) => one.id === warning.id)!;
  const sound = useSound(file.id, cue.from);
  const solution = useRead(
    (library) => library.readSolution(view.layer.id, warning.id, warning.fault),
    `solution ${warning.id} ${warning.fault} ${view.undo}`,
  ).value;
  const [picked, setPicked] = useState<string | null>(null);
  const way = picked ?? (solution ? "fix" : "write");
  const lines = solution && solution.text !== cue.text;
  const apply = () =>
    run(async () => {
      if (way === "fix") return void (await library.fixCaptions(view.layer.id, [[warning.id, warning.fault]]));
      if (way === "accept") return library.acceptCaption(view.layer.id, warning.id, warning.fault);
      location.hash = hrefOf(
        { page: "media", media: file.id, step: "captions" },
        { language: view.layer.language, at: String(cue.from) },
      );
    });
  return (
    <Panel title={fill(t.solve, { number: words.number(number) })}>
      <p className="text-transcript preview" dir="auto" lang={view.layer.language}>
        {way === "fix" && solution ? solution.text : cue.text}
      </p>
      <RadioCards
        label={t.ways}
        hideLabel
        value={way}
        onChange={setPicked}
        options={[
          ...(solution
            ? [
                {
                  value: "fix",
                  label: lines
                    ? t.rewrap
                    : fill(solution.to > cue.to ? t.extend : t.shorten, { time: formatTime(solution.to, true) }),
                  hint: lines ? t.rewrapHint : fill(t.speedAfter, { count: solution.speed }),
                },
              ]
            : []),
          { value: "write", label: t.write, hint: t.writeHint },
          { value: "accept", label: t.accept, hint: t.acceptHint },
        ]}
      />
      <div className="line">
        <Button icon="play" onClick={() => sound.play(cue.from, cue.to)}>
          {text.editor.play}
        </Button>
        <Button variant="strong" onClick={apply}>
          {way === "write" ? t.open : t.apply}
        </Button>
      </div>
      <p className="quiet text-small">{t.never}</p>
    </Panel>
  );
}
