import { uiTextEn, uiTextPtBR, UiTextProvider } from "@cuebrook/ui";
import { createContext, useContext, useMemo, type ReactNode } from "react";
import type { Language } from "../settings.ts";
import { en } from "./messages.en.ts";
import { ptBR } from "./messages.pt-BR.ts";

export type Messages = typeof ptBR;
export const catalogues: Record<Language, Messages> = { "pt-BR": ptBR, en };

/** Makes every sentence 40% longer, to find layouts that only fit one language. */
export function stretch<T>(node: T): T {
  if (typeof node === "string") {
    const extra = Math.ceil(node.length * 0.4);
    return `${node}${" ampliado".repeat(Math.ceil(extra / 9)).slice(0, extra)}` as T;
  }
  if (Array.isArray(node)) return node.map(stretch) as T;
  return Object.fromEntries(Object.entries(node as object).map(([key, value]) => [key, stretch(value)])) as T;
}

const Context = createContext<Messages>(ptBR);
export const useText = () => useContext(Context);
const Spoken = createContext<Language>("pt-BR");
export const useLanguage = () => useContext(Spoken);

export function TextProvider(props: { language: Language; stretched?: boolean; children: ReactNode }) {
  const { language, stretched, children } = props;
  const [app, kit] = useMemo(() => {
    const pair = [catalogues[language], language === "en" ? uiTextEn : uiTextPtBR] as const;
    return stretched ? ([stretch(pair[0]), stretch(pair[1])] as const) : pair;
  }, [language, stretched]);
  return (
    <Spoken value={language}>
      <Context value={app}>
        <UiTextProvider text={kit}>{children}</UiTextProvider>
      </Context>
    </Spoken>
  );
}
