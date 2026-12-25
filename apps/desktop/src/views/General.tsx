import { Button, PageHeader, Panel, Segmented, Select, Toggle } from "@cuebrook/ui";
import { useId } from "react";
import { useText } from "../lib/i18n/index.tsx";
import { choices, defaults, type Settings } from "../lib/settings.ts";

export function General({ settings, onChange }: { settings: Settings; onChange: (part: Partial<Settings>) => void }) {
  const text = useText();
  const t = text.general;
  return (
    <>
      <PageHeader
        title={text.sections.general}
        actions={<Button onClick={() => onChange(defaults)}>{t.restore}</Button>}
      />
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
