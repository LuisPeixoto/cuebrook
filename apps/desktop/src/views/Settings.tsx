import { Button, PageHeader } from "@cuebrook/ui";
import type { ReactNode } from "react";
import { Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";
import { hrefOf, sections, type Section } from "../lib/router.ts";
import { defaults, type Settings } from "../lib/settings.ts";
import { useDesk } from "../lib/use-library.tsx";
import { About } from "./About.tsx";
import { Automation } from "./Automation.tsx";
import { Diagnostics, ReportButton } from "./Diagnostics.tsx";
import { General } from "./General.tsx";
import { Performance } from "./Performance.tsx";
import { Shortcuts } from "./Shortcuts.tsx";
import { Privacy } from "./Privacy.tsx";
import { LookForUpdates, Updates } from "./Updates.tsx";

export function SettingsPages(props: {
  section: Section;
  query?: URLSearchParams;
  settings: Settings;
  onChange: (part: Partial<Settings>) => void;
  /** The page of components, that is loaded only when someone opens it. */ children: ReactNode;
}) {
  const { section, settings, onChange } = props;
  const text = useText();
  const { library, run } = useDesk();
  const description = {
    general: undefined,
    shortcuts: text.shortcuts.description,
    performance: text.performance.description,
    privacy: text.privacy.description,
    updates: text.updates.description,
    automation: text.automation.description,
    diagnostics: text.diagnostics.description,
    components: undefined,
    about: undefined,
  }[section];
  return (
    <>
      <PageHeader
        title={text.sections[section]}
        description={description}
        actions={
          (section === "general" && (
            <Button onClick={() => onChange({ ...defaults, welcomed: settings.welcomed, keys: settings.keys })}>
              {text.general.restore}
            </Button>
          )) ||
          (section === "shortcuts" && (
            <Button disabled={!settings.keys} onClick={() => onChange({ keys: undefined })}>
              {text.shortcuts.restore}
            </Button>
          )) ||
          (section === "updates" && <LookForUpdates />) ||
          (section === "diagnostics" && (
            <>
              <Button onClick={() => run(() => library.openFolder("logs"))}>{text.diagnostics.openLogs}</Button>
              <ReportButton />
            </>
          ))
        }
      />
      <div className="settings">
        <nav className="settings-nav" aria-label={text.sectionsLabel}>
          {sections.map((id) => (
            <a
              key={id}
              href={hrefOf({ page: "settings", section: id })}
              aria-current={id === section ? "page" : undefined}
            >
              {text.sections[id]}
            </a>
          ))}
        </nav>
        <div className="settings-body">
          {section === "general" && <General settings={settings} onChange={onChange} />}
          {section === "shortcuts" && <Shortcuts />}
          {section === "performance" && <Performance settings={settings} onChange={onChange} />}
          {section === "privacy" && <Privacy settings={settings} onChange={onChange} query={props.query} />}
          {section === "updates" && <Updates />}
          {section === "automation" && <Automation />}
          {section === "diagnostics" && <Diagnostics />}
          {section === "components" && props.children}
          {section === "about" && <About />}
          {(section === "general" || section === "about") && <Ready />}
        </div>
      </div>
    </>
  );
}
