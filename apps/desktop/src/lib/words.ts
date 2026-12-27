import { fill } from "@cuebrook/ui";
import { useMemo } from "react";
import { useLanguage, useText, type Messages } from "./i18n/index.tsx";
import type { Language } from "./settings.ts";

const DAY = 24 * 60 * 60 * 1000;
const dayOf = (at: number) => new Date(at).setHours(0, 0, 0, 0);

/** Numbers, sizes, durations and dates, in the language of the interface. */
export function makeWords(language: Language, text: Messages, now = () => Date.now()) {
  const plural = new Intl.PluralRules(language);
  const number = (value: number, digits = 0) =>
    // The hyphen of the keyboard is too short beside a number.
    new Intl.NumberFormat(language, { maximumFractionDigits: digits }).format(value).replace("-", "−");
  const clock = new Intl.DateTimeFormat(language, { hour: "2-digit", minute: "2-digit", hour12: false });
  const long = new Intl.DateTimeFormat(language, { day: "numeric", month: "short", year: "numeric" });
  // "3 nov. 2026" and not "3 de nov. de 2026": the tables have no room for the prepositions.
  const date = (at: number) =>
    long
      .formatToParts(at)
      .map(({ type, value }) => (type === "literal" ? value.replace(/ de /g, " ") : value))
      .join("");
  const languages = new Intl.DisplayNames(language, { type: "language" });
  return {
    number,
    /** "1 mídia", "14 mídias". */
    count: (value: number, forms: { one: string; other: string }) =>
      fill(plural.select(value) === "one" && value !== 0 ? forms.one : forms.other, { count: number(value) }),
    size(bytes: number) {
      const units = ["B", "KB", "MB", "GB", "TB"];
      let [value, unit] = [bytes, 0];
      while (value >= 1000 && unit < units.length - 1) {
        value /= 1000;
        unit += 1;
      }
      return `${number(value, value < 10 && unit > 1 ? 1 : 0)}\u00a0${units[unit]}`;
    },
    /** Millionths of a dollar as "US$ 0,27". Less than a cent is not nothing. */
    money: (micros: number) =>
      new Intl.NumberFormat(language, {
        style: "currency",
        currency: "USD",
        maximumFractionDigits: micros > 0 && micros < 10_000 ? 4 : 2,
      }).format(micros / 1e6),
    /** "1 h 12 min", "24 min", "38 s". */
    duration(ms: number | null) {
      if (ms === null) return text.media.unknown;
      const seconds = Math.round(ms / 1000);
      if (seconds < 60) return `${seconds}\u00a0s`;
      if (seconds < 600 && seconds % 60) {
        return `${Math.floor(seconds / 60)}\u00a0min\u00a0${String(seconds % 60).padStart(2, "0")}\u00a0s`;
      }
      const minutes = Math.round(seconds / 60);
      if (minutes < 60) return `${minutes}\u00a0min`;
      return `${Math.floor(minutes / 60)}\u00a0h\u00a0${String(minutes % 60).padStart(2, "0")}\u00a0min`;
    },
    date,
    /** "09:30". */ clock: (at: number) => clock.format(at),
    /** "Hoje, 14:20", "Ontem, 18:02", "3 de nov. de 2026". */
    when(at: number) {
      const days = Math.round((dayOf(now()) - dayOf(at)) / DAY);
      if (days === 0) return fill(text.dates.today, { time: clock.format(at) });
      if (days === 1) return fill(text.dates.yesterday, { time: clock.format(at) });
      return date(at);
    },
    exact: (at: number) => `${date(at)}, ${new Date(at).toLocaleTimeString(language, { hour12: false })}`,
    /** What a record has for the language of the interface, or for the nearest one. */
    inLanguage: (record: Record<string, string>) =>
      record[language] ?? record[language.split("-")[0]] ?? record.en ?? Object.values(record)[0] ?? "",
    language(code: string) {
      try {
        const name = languages.of(code) ?? code;
        return name.charAt(0).toLocaleUpperCase(language) + name.slice(1);
      } catch {
        // The files bring codes of their own, and not all of them are in the standard.
        return code;
      }
    },
  };
}
export type Words = ReturnType<typeof makeWords>;

export function useWords(): Words {
  const [language, text] = [useLanguage(), useText()];
  return useMemo(() => makeWords(language, text), [language, text]);
}

/** The languages a project can have as the main one, with the most spoken in recordings first. */
export const languageCodes =
  "pt-BR pt-PT en es fr de it ru uk pl nl sv no da fi cs sk ro hu el bg hr sr tr ar he fa hi bn ur ta te id ms vi th zh-Hans zh-Hant ja ko ca gl eu".split(
    " ",
  );
