import type { Category, Term } from "./library.ts";

const DAY = 86_400_000;
/** Offices change. After this many days, one asks to be checked again. */
export const DAYS = 90;

/** The groups of the list, with what goes in each one. */
export const groups = {
  places: ["place"],
  officials: ["official", "name"],
  organisations: ["organisation"],
  parties: ["party"],
  institutions: ["institution"],
  military: ["military", "diplomacy"],
  acronyms: ["acronym"],
  technical: ["economy"],
  none: ["other"],
} as const satisfies Record<string, Category[]>;
export type Group = keyof typeof groups;

export const groupOf = (term: Pick<Term, "category">): Group =>
  (Object.keys(groups) as Group[]).find((key) =>
    (groups[key] as readonly string[]).includes(term.category ?? "other"),
  ) ?? "none";

/** An office that nobody checked, or that was checked too long ago. */
export function isDue(term: Pick<Term, "office">, now = Date.now()): boolean {
  if (!term.office) return false;
  const checked = Date.parse(term.office.checked);
  return Number.isNaN(checked) || now - checked > DAYS * DAY;
}
