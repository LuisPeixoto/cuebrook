import { useSyncExternalStore } from "react";

export const sections = ["general", "components", "about"] as const;
export type Section = (typeof sections)[number];

const listen = (changed: () => void) => {
  addEventListener("hashchange", changed);
  return () => removeEventListener("hashchange", changed);
};
/** The address after `#`, such as `/settings/general?theme=dark`. */
export const useRoute = () => useSyncExternalStore(listen, () => location.hash.slice(1));

export function parseRoute(route: string): { section: Section; query: URLSearchParams } {
  const [path, query] = route.split("?");
  const name = path.split("/")[2] as Section;
  return { section: sections.includes(name) ? name : "general", query: new URLSearchParams(query) };
}
export const hrefOf = (section: Section) => `#/settings/${section}`;
