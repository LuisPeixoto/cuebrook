import { useSyncExternalStore } from "react";

export const sections = [
  "general",
  "shortcuts",
  "performance",
  "privacy",
  "updates",
  "automation",
  "diagnostics",
  "components",
  "about",
] as const;
export type Section = (typeof sections)[number];

export const steps = [
  "audio",
  "transcript",
  "results",
  "speakers",
  "translation",
  "languages",
  "compare",
  "find",
  "changes",
  "export",
  "captions",
  "style",
  "check",
  "video",
  "dubbing",
  "analysis",
  "review",
  "context",
] as const;
export type Step = (typeof steps)[number];

export type Place =
  | { page: "home" }
  | { page: "projects" }
  | { page: "import"; project?: string }
  | { page: "project"; project: string }
  | { page: "project-settings"; project: string }
  | { page: "welcome" }
  | { page: "models" }
  | { page: "model"; model: string }
  | { page: "benchmark" }
  | { page: "providers" }
  | { page: "plugins" }
  | { page: "record" }
  | { page: "live" }
  | { page: "live-end"; media: string }
  | { page: "floating" }
  | { page: "history" }
  | { page: "notices" }
  | { page: "glossaries" }
  | { page: "library" }
  | { page: "backup" }
  | { page: "subtitles" }
  | { page: "translate"; media: string }
  | { page: "media"; media: string; step: Step }
  | { page: "tasks" }
  | { page: "transcribe" }
  | { page: "task"; task: string }
  | { page: "settings"; section: Section };
export type Route = Place & { query: URLSearchParams };

const listen = (changed: () => void) => {
  addEventListener("hashchange", changed);
  return () => removeEventListener("hashchange", changed);
};
/** The address after `#`, such as `/settings/general?theme=dark`. */
export const useAddress = () => useSyncExternalStore(listen, () => location.hash.slice(1));

export function parseRoute(address: string): Route {
  const [path, rest] = address.split("?");
  const [, page, second, third] = path.split("/");
  const query = new URLSearchParams(rest);
  if (page === "settings") {
    return { page, section: sections.includes(second as Section) ? (second as Section) : "general", query };
  }
  if (page === "models" && second === "benchmark") return { page: "benchmark", query };
  if (page === "models" && second) return { page: "model", model: decodeURIComponent(second), query };
  if (page === "media" && second) {
    if (third === "translate") return { page: "translate", media: second, query };
    return { page, media: second, step: steps.includes(third as Step) ? (third as Step) : "transcript", query };
  }
  if (page === "task" && second) return { page, task: second, query };
  if (page === "live" && second) return { page: "live-end", media: second, query };
  if (
    page === "projects" ||
    page === "record" ||
    page === "live" ||
    page === "floating" ||
    page === "import" ||
    page === "welcome" ||
    page === "models" ||
    page === "providers" ||
    page === "plugins" ||
    page === "history" ||
    page === "glossaries" ||
    page === "library" ||
    page === "backup" ||
    page === "subtitles" ||
    page === "notices" ||
    page === "tasks" ||
    page === "transcribe"
  ) {
    return { page, query };
  }
  if (page === "project" && second) {
    if (third === "import") return { page: "import", project: second, query };
    return { page: third === "settings" ? "project-settings" : "project", project: second, query };
  }
  return { page: "home", query };
}

export function hrefOf(place: Place, query: Record<string, string> = {}): string {
  const path = {
    home: () => "/home",
    projects: () => "/projects",
    welcome: () => "/welcome",
    models: () => "/models",
    model: () => `/models/${encodeURIComponent((place as { model: string }).model)}`,
    benchmark: () => "/models/benchmark",
    providers: () => "/providers",
    plugins: () => "/plugins",
    record: () => "/record",
    live: () => "/live",
    "live-end": () => `/live/${(place as { media: string }).media}`,
    floating: () => "/floating",
    history: () => "/history",
    notices: () => "/notices",
    glossaries: () => "/glossaries",
    library: () => "/library",
    backup: () => "/backup",
    subtitles: () => "/subtitles",
    translate: () => `/media/${(place as { media: string }).media}/translate`,
    media: () => `/media/${(place as { media: string }).media}/${(place as { step: Step }).step}`,
    tasks: () => "/tasks",
    transcribe: () => "/transcribe",
    task: () => `/task/${"task" in place && place.task}`,
    import: () => ("project" in place && place.project ? `/project/${place.project}/import` : "/import"),
    project: () => `/project/${"project" in place && place.project}`,
    "project-settings": () => `/project/${"project" in place && place.project}/settings`,
    settings: () => `/settings/${"section" in place && place.section}`,
  }[place.page]();
  const rest = new URLSearchParams(query).toString();
  return `#${path}${rest && `?${rest}`}`;
}
export const go = (place: Place, query?: Record<string, string>) => {
  location.hash = hrefOf(place, query);
};
