import { AppShell, Button, Notice } from "@cuebrook/ui";
import { lazy, Suspense, useEffect, useState } from "react";
import { backend } from "./lib/backend.ts";
import { TextProvider, useText } from "./lib/i18n/index.tsx";
import { hrefOf, parseRoute, sections, useRoute, type Section } from "./lib/router.ts";
import { applySettings, readSettings, type Settings } from "./lib/settings.ts";
import { About } from "./views/About.tsx";
import { General } from "./views/General.tsx";

const Components = lazy(() => import("./views/Components.tsx"));

type Problem = { kind: "load" | "save"; detail: string };

export function App({ initial, problem }: { initial: Settings; problem?: string }) {
  const { section, query } = parseRoute(useRoute());
  const [saved, setSaved] = useState(initial);
  const [trouble, setTrouble] = useState<Problem | undefined>(problem ? { kind: "load", detail: problem } : undefined);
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

  const change = (part: Partial<Settings>) => {
    const next = { ...saved, ...part };
    setSaved(next);
    backend.saveSettings(next).then(
      () => setTrouble(undefined),
      (error) => setTrouble({ kind: "save", detail: String(error) }),
    );
  };

  return (
    <TextProvider language={language} stretched={query.has("stretch")}>
      <Frame section={section} trouble={trouble} onClose={() => setTrouble(undefined)}>
        {section === "general" && <General settings={settings} onChange={change} />}
        {section === "components" && (
          <Suspense>
            <Components />
          </Suspense>
        )}
        {section === "about" && <About />}
        {section !== "components" && <Ready />}
      </Frame>
    </TextProvider>
  );
}

/** Tells the checks that the view of this address is on screen. */
export function Ready() {
  const route = useRoute();
  useEffect(() => {
    document.documentElement.dataset.ready = route;
  }, [route]);
  return null;
}

function Frame(props: { section: Section; trouble?: Problem; onClose: () => void; children: React.ReactNode }) {
  const { section, trouble, onClose, children } = props;
  const text = useText();
  return (
    <AppShell
      nav={[{ id: "settings", label: text.nav.settings, icon: "gear", href: hrefOf("general") }]}
      active="settings"
      location={`${text.nav.settings} / ${text.sections[section]}`}
    >
      {trouble && (
        <Notice
          tone="warning"
          title={text.problems[trouble.kind]}
          actions={<Button onClick={onClose}>{text.problems.close}</Button>}
        >
          {trouble.kind === "load" ? text.problems.loadHint : text.problems.saveHint} {trouble.detail}
        </Notice>
      )}
      <div className="settings">
        <nav className="settings-nav" aria-label={text.sectionsLabel}>
          {sections.map((id) => (
            <a key={id} href={hrefOf(id)} aria-current={id === section ? "page" : undefined}>
              {text.sections[id]}
            </a>
          ))}
        </nav>
        <div className="settings-body">{children}</div>
      </div>
    </AppShell>
  );
}
