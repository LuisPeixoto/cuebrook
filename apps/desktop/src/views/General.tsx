import { Button, Panel, Segmented, Select, Toggle } from "@cuebrook/ui";
import { useId } from "react";
import { useText } from "../lib/i18n/index.tsx";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { NoticeChoice } from "./Notices.tsx";
import { choices, type Settings } from "../lib/settings.ts";

export function General({ settings, onChange }: { settings: Settings; onChange: (part: Partial<Settings>) => void }) {
  const text = useText();
  const t = text.general;
  const { library, run } = useDesk();
  const styles = useRead((library) => library.readStyles(), "styles", "library").value;
  const health = useRead((library) => library.readHealth(), "health").value;
  return (
    <>
      <Panel title={t.theme}>
        <ThemeChoice value={settings.theme} onChange={(theme) => onChange({ theme })} />
      </Panel>
      <div className="settings-pair">
        <Panel title={t.sizeAndMotion}>
          <Segmented
            label={t.text}
            showLabel
            options={choices.text.map((value) => ({ value, label: t.texts[value] }))}
            value={settings.text}
            onChange={(value) => onChange({ text: value as Settings["text"] })}
          />
          <Toggle
            label={t.reduceMotion}
            hint={t.reduceMotionHint}
            checked={settings.motion === "reduced"}
            onChange={(on) => onChange({ motion: on ? "reduced" : "system" })}
          />
          <Toggle
            label={t.highContrast}
            hint={t.highContrastHint}
            checked={settings.contrast === "high"}
            onChange={(on) => onChange({ contrast: on ? "high" : "normal" })}
          />
        </Panel>
        <Panel title={t.languageAndRegion}>
          <Select
            label={t.language}
            options={choices.language.map((value) => ({ value, label: t.languages[value] }))}
            value={settings.language}
            onChange={(event) => onChange({ language: event.target.value as Settings["language"] })}
          />
        </Panel>
      </div>
      <Panel title={text.style.defaultTitle}>
        <Select
          label={text.style.default}
          value={settings.captionStyle ?? "documentary"}
          onChange={(event) => onChange({ captionStyle: event.target.value })}
          options={[
            ...(styles?.ready ?? []).map((one) => ({
              value: one.id,
              label: text.style.ready[one.id as keyof typeof text.style.ready],
            })),
            ...(styles?.own ?? []).map((one) => ({ value: one.id, label: one.name })),
          ]}
        />
      </Panel>
      <NoticeChoice settings={settings} onChange={onChange} />
      <Panel title={t.workspace}>
        <div className="settings-pair">
          <Select
            label={t.startup}
            options={choices.startup.map((value) => ({ value, label: t.startups[value] }))}
            value={settings.startup}
            onChange={(event) => onChange({ startup: event.target.value as Settings["startup"] })}
          />
          <div className="stack">
            <h3 className="text-small quiet-title">{t.home}</h3>
            {health && <p className="path">{health.home}</p>}
            <p className="quiet text-small">{t.homeHint}</p>
            <div>
              <Button icon="folder" onClick={() => run(() => library.openFolder("home"))}>
                {text.privacy.openHome}
              </Button>
            </div>
          </div>
        </div>
      </Panel>
    </>
  );
}

/** Each option shows a small window drawn with the real colours of that theme. */
function ThemeChoice({ value, onChange }: { value: Settings["theme"]; onChange: (theme: Settings["theme"]) => void }) {
  const t = useText().general;
  const name = useId();
  return (
    <fieldset className="themes">
      <legend className="cb-hidden">{t.theme}</legend>
      {choices.theme.map((theme) => (
        <label key={theme} className="theme">
          <input type="radio" name={name} checked={theme === value} onChange={() => onChange(theme)} />
          <span className="theme-picture" aria-hidden="true">
            {(theme === "system" ? (["light", "dark"] as const) : [theme]).map((shown) => (
              <span key={shown} data-theme={shown}>
                <i />
                <b />
                <b />
                <em />
              </span>
            ))}
          </span>
          <span className="theme-name">{t.themes[theme]}</span>
        </label>
      ))}
    </fieldset>
  );
}
