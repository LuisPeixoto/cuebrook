import {
  Button,
  Checkbox,
  Dialog,
  fill,
  IconButton,
  MenuButton,
  PageHeader,
  Panel,
  Segmented,
  Select,
  Slider,
  SpeakerName,
  Swatches,
  TextField,
  Toggle,
} from "@cuebrook/ui";
import { useEffect, useMemo, useState } from "react";
import { Reading, Ready } from "../../App.tsx";
import { useText } from "../../lib/i18n/index.tsx";
import type { CaptionView, Drawn, Media, Style, StyleView } from "../../lib/library.ts";
import { hrefOf } from "../../lib/router.ts";
import { useSound, useSpot } from "../../lib/sound.ts";
import { captionColors } from "../../lib/caption-colors.ts";
import { useDesk, useRead } from "../../lib/use-library.tsx";
import { useWords } from "../../lib/words.ts";
import { NoCaptions, useCaptions } from "./Captions.tsx";
import { Film, type Ratio } from "./Film.tsx";

export function CaptionStyle({ media, query }: { media: string; query: URLSearchParams }) {
  const { states, file, view, problem } = useCaptions(media, query.get("language"));
  const styles = useRead((library) => library.readStyles(), "styles", "library").value;
  if (states && !states.length) return <NoCaptions media={media} />;
  if (!view || !file || !styles) return <Reading problem={problem} />;
  return <Page key={view.layer.id} file={file} view={view} styles={styles} />;
}

function Page({
  file,
  view,
  styles,
}: {
  file: Media;
  view: CaptionView;
  styles: { ready: StyleView[]; own: StyleView[] };
}) {
  const text = useText();
  const t = text.style;
  const words = useWords();
  const { library, run } = useDesk();
  const [style, setStyle] = useState(view.style);
  const [ratio, setRatio] = useState<Ratio>("16 / 9");
  const [safe, setSafe] = useState(false);
  const [naming, setNaming] = useState<StyleView | null>(null);
  const [said, setSaid] = useState("");
  const fonts = useRead((library) => library.readFonts(), "fonts").value ?? [];
  const speakers = useRead((library) => library.readSpeakers(file.id), `speakers ${file.id}`, "library").value ?? [];
  // The first subtitle of some size says more about a style than a short one.
  const cue = view.cues.find((one) => one.text.length > 14) ?? view.cues[0];
  const sound = useSound(file.id, cue ? cue.from + Math.min(700, (cue.to - cue.from) / 2) : 0);
  const playing = useSpot(sound, (spot) => spot.playing);
  const set = (part: Partial<Style>) => (setStyle({ ...style, ...part }), setSaid(""));
  const all = [
    ...styles.ready.map((one) => ({ ...one, name: t.ready[one.id as keyof typeof t.ready] })),
    ...styles.own,
  ];
  const same = (one: Style) => JSON.stringify(one) === JSON.stringify(style);
  const current = all.find((one) => same(one.style));
  const apply = async () => {
    const done = await run(async () => (await library.setStyle(view.layer.id, style, true), true));
    if (done) setSaid(t.applied);
  };
  const { colors, grounds, lights } = captionColors;
  const swatches = (
    label: string,
    list: readonly { value: string; name: string }[],
    value: string,
    key: keyof Style,
  ) => (
    <Swatches
      label={label}
      value={value}
      onChange={(color) => set({ [key]: color })}
      colors={(list.some((one) => one.value === value) ? list : [...list, { value, name: "own" }]).map((one) => ({
        value: one.value,
        name: t.colors[one.name as keyof typeof t.colors],
      }))}
    />
  );
  const back = { page: "media", media: file.id } as const;
  return (
    <>
      <PageHeader
        title={t.title}
        description={t.description}
        actions={
          <>
            <span role="status" className="quiet text-small">
              {said}
            </span>
            <Button href={hrefOf({ ...back, step: "captions" }, { language: view.layer.language })}>{t.back}</Button>
            <Button icon="star" onClick={() => setNaming({ id: crypto.randomUUID(), name: "", style })}>
              {t.save}
            </Button>
            <Button variant="primary" onClick={apply}>
              {t.apply}
            </Button>
          </>
        }
      />
      <div className="style-page">
        <div className="stack">
          <h2 className="text-strong">{t.models}</h2>
          {styles.ready.map((one) => (
            <Sample
              key={one.id}
              name={t.ready[one.id as keyof typeof t.ready]}
              style={one.style}
              language={view.layer.language}
              on={current?.id === one.id}
              onPick={() => (setStyle(one.style), setSaid(""))}
            />
          ))}
          {styles.own.length > 0 && <h2 className="text-strong">{t.mine}</h2>}
          {styles.own.map((one) => (
            <div key={one.id} className="cb-item">
              <Sample
                name={one.name}
                style={one.style}
                language={view.layer.language}
                on={current?.id === one.id}
                onPick={() => (setStyle(one.style), setSaid(""))}
              />
              <MenuButton
                name={one.name}
                items={[
                  { id: "update", label: t.update },
                  { id: "rename", label: t.rename },
                  { id: "remove", label: text.common.remove, danger: true },
                ]}
                onPick={(id) => {
                  if (id === "update") void run(() => library.saveStyle(one.id, one.name, style));
                  if (id === "rename") setNaming(one);
                  if (id === "remove") void run(() => library.removeStyle(one.id));
                }}
              />
            </div>
          ))}
        </div>
        <div className="stack">
          <div className="film" data-ratio={ratio}>
            <Film
              media={file}
              sound={sound}
              ratio={ratio}
              safe={safe}
              overlay={{ layer: view.layer.id, style, version: view.undo }}
            />
          </div>
          <div className="line">
            <span className="cb-row">
              <IconButton
                icon={playing ? "pause" : "play"}
                label={text.shortcuts.actions.playPause}
                filled
                onClick={() => (playing ? sound.pause() : sound.play(cue?.from ?? 0, cue?.to ?? null))}
              />
              <Segmented
                label={t.ratio}
                value={ratio}
                onChange={(value) => setRatio(value as Ratio)}
                options={(["16 / 9", "9 / 16", "1 / 1"] as const).map((value) => ({
                  value,
                  label: value.replace(/ \/ /, ":"),
                }))}
              />
            </span>
            <Checkbox label={t.safe} checked={safe} onChange={setSafe} />
          </div>
          <Panel title={t.words}>
            <div className="pair">
              <Segmented
                label={t.mode}
                showLabel
                value={style.mode}
                onChange={(mode) => set({ mode: mode as Style["mode"] })}
                options={(["sentence", "word", "highlight"] as const).map((value) => ({
                  value,
                  label: t.modes[value],
                }))}
              />
              <Select
                label={t.animation}
                value={style.animation}
                onChange={(event) => set({ animation: event.target.value as Style["animation"] })}
                options={(["none", "fade", "rise", "pop"] as const).map((value) => ({
                  value,
                  label: t.animations[value],
                }))}
              />
              <Slider
                label={t.entrance}
                min={0}
                max={600}
                step={20}
                value={style.entrance}
                disabled={style.animation === "none"}
                format={(value) => fill(text.captions.milliseconds, { count: value })}
                onChange={(entrance) => set({ entrance })}
              />
              {swatches(t.highlight, lights, style.highlight, "highlight")}
            </div>
          </Panel>
          <Panel title={t.bySpeaker}>
            <div className="line">
              <span className="cb-row">
                {speakers.length ? (
                  speakers.map((one) => (
                    <SpeakerName key={one.id} tone={one.tone}>
                      {one.name}
                    </SpeakerName>
                  ))
                ) : (
                  <span className="quiet text-small">{t.noSpeakers}</span>
                )}
              </span>
              <Toggle label={t.use} checked={style.bySpeaker} onChange={(bySpeaker) => set({ bySpeaker })} />
            </div>
          </Panel>
        </div>
        <Panel title={t.look}>
          <div className="pair">
            <Select
              label={t.font}
              value={style.font}
              onChange={(event) => set({ font: event.target.value })}
              options={[...new Set([style.font, ...fonts])].map((value) => ({ value, label: value }))}
            />
            <TextField
              label={t.size}
              type="number"
              min={12}
              max={300}
              value={style.size}
              onChange={(event) => event.target.valueAsNumber > 0 && set({ size: event.target.valueAsNumber })}
            />
          </div>
          <div className="cb-row">
            <IconButton icon="bold" label={t.bold} pressed={style.bold} onClick={() => set({ bold: !style.bold })} />
            <IconButton
              icon="italic"
              label={t.italic}
              pressed={style.italic}
              onClick={() => set({ italic: !style.italic })}
            />
            <Segmented
              label={t.side}
              value={style.side}
              onChange={(side) => set({ side: side as Style["side"] })}
              options={(["left", "center", "right"] as const).map((value) => ({ value, label: t.sideNames[value] }))}
            />
          </div>
          {swatches(t.color, colors, style.color, "color")}
          <Slider
            label={t.opacity}
            value={style.opacity}
            format={(value) => `${value}%`}
            onChange={(opacity) => set({ opacity })}
          />
          <Slider
            label={t.outline}
            max={12}
            value={style.outline}
            format={(value) => fill(t.pixels, { count: value })}
            onChange={(outline) => set({ outline })}
          />
          {style.outline > 0 && swatches(t.outlineColor, grounds, style.outlineColor, "outlineColor")}
          <Slider
            label={t.shadow}
            step={10}
            value={style.shadow}
            format={(value) => t.shadows[value === 0 ? 0 : value < 40 ? 1 : value < 75 ? 2 : 3]}
            onChange={(shadow) => set({ shadow })}
          />
          <Checkbox
            label={t.background}
            checked={style.background !== null}
            onChange={(on) => set({ background: on ? grounds[0].value : null })}
          />
          {style.background !== null && (
            <>
              {swatches(t.background, grounds, style.background, "background")}
              <Slider
                label={t.backgroundOpacity}
                value={style.backgroundOpacity}
                format={(value) => `${value}%`}
                onChange={(backgroundOpacity) => set({ backgroundOpacity })}
              />
            </>
          )}
          <Slider label={t.spacing} min={-5} max={30} value={style.spacing} onChange={(spacing) => set({ spacing })} />
          <Slider
            label={t.lineHeight}
            min={0.9}
            max={2}
            step={0.05}
            value={style.lineHeight}
            format={(value) => words.number(value, 2)}
            onChange={(lineHeight) => set({ lineHeight })}
          />
          <Segmented
            label={t.spot}
            showLabel
            value={style.spot}
            onChange={(spot) => set({ spot: spot as Style["spot"] })}
            options={(["top", "middle", "bottom"] as const).map((value) => ({ value, label: t.spots[value] }))}
          />
          <Slider
            label={t.margin}
            max={40}
            value={style.margin}
            format={(value) => `${value}%`}
            onChange={(margin) => set({ margin })}
          />
          <Slider
            label={t.sides}
            max={30}
            value={style.sides}
            format={(value) => `${value}%`}
            onChange={(sides) => set({ sides })}
          />
          <Button full onClick={() => setStyle(view.style)}>
            {t.restore}
          </Button>
        </Panel>
      </div>
      {naming && (
        <NameStyle
          one={naming}
          onClose={() => setNaming(null)}
          onSave={async (name) => {
            await run(() => library.saveStyle(naming.id, name, naming.style));
            setNaming(null);
          }}
        />
      )}
      <Ready />
    </>
  );
}

function NameStyle({ one, onSave, onClose }: { one: StyleView; onSave: (name: string) => void; onClose: () => void }) {
  const text = useText();
  const [name, setName] = useState(one.name);
  return (
    <Dialog
      open
      onClose={onClose}
      title={text.style.save}
      actions={
        <>
          <Button onClick={onClose}>{text.common.cancel}</Button>
          <Button variant="primary" disabled={!name.trim()} onClick={() => onSave(name)}>
            {text.style.save}
          </Button>
        </>
      }
    >
      <TextField
        label={text.common.name}
        autoFocus
        maxLength={80}
        value={name}
        onChange={(event) => setName(event.target.value)}
        onKeyDown={(event) => event.key === "Enter" && name.trim() && !event.nativeEvent.isComposing && onSave(name)}
      />
    </Dialog>
  );
}

/** A style as it really looks, drawn by the core. */
export function Sample(props: { name: string; style: Style; language: string; on: boolean; onPick: () => void }) {
  const { name, style, on, onPick } = props;
  const t = useText().style;
  const { library } = useDesk();
  const [drawn, setDrawn] = useState<Drawn | null>(null);
  const key = JSON.stringify(style);
  const whole = useMemo(() => JSON.parse(key) as Style, [key]);
  useEffect(() => {
    let gone = false;
    // In a small picture the letters of a video would not be read, so the sample is larger.
    const sample = {
      ...whole,
      size: whole.size * 5.4,
      outline: whole.outline * 5,
      spot: "middle" as const,
      sides: 2,
    };
    library.drawSample(t.sample, "pt-BR", sample, 1_100, 640, 216).then(
      (picture) => !gone && setDrawn(picture),
      () => {},
    );
    return () => void (gone = true);
  }, [library, whole, t.sample]);
  return (
    <button type="button" className="sample" aria-pressed={on} onClick={onPick}>
      <span>
        {drawn && (
          <img
            src={drawn.image}
            alt=""
            style={{ left: `${drawn.x / 6.4}%`, top: `${drawn.y / 2.16}%`, width: `${drawn.width / 6.4}%` }}
          />
        )}
      </span>
      <strong>{name}</strong>
    </button>
  );
}
