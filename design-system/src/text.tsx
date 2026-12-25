import { createContext, useContext, type ReactNode } from "react";

/** The few sentences the kit itself says. The app gives them in its language through `UiTextProvider`. */
export const ptBR = {
  allLocal: "Tudo neste computador",
  sendingTo: "Enviando para {name}",
  remove: "Tirar {name}",
  mainMenu: "Principal",
  actions: "Ações",
  moreActions: "Ações de {name}",
  nothingYet: "Nada por aqui ainda.",
  widthOf: "Largura: {name}",
  closeNotice: "Fechar aviso",
  dropToAdd: "Solte para adicionar",
  timeline: "Linha do tempo",
  previous: "Trecho anterior",
  next: "Próximo trecho",
  play: "Reproduzir",
  pause: "Pausar",
  uncertainWord: "Palavra incerta. Ouça antes de aprovar.",
  readingSpeed: "{value} caracteres por segundo, limite {limit}",
  tooFast: "Rápida demais",
  tooLoud: "Alto demais",
  review: { pending: "Pendente", reviewed: "Revisado", approved: "Aprovado", outdated: "Desatualizado" },
};
export type UiText = typeof ptBR;

export const en: UiText = {
  allLocal: "Everything on this computer",
  sendingTo: "Sending to {name}",
  remove: "Remove {name}",
  mainMenu: "Main",
  actions: "Actions",
  moreActions: "Actions for {name}",
  nothingYet: "Nothing here yet.",
  widthOf: "Width: {name}",
  closeNotice: "Close notice",
  dropToAdd: "Drop to add",
  timeline: "Timeline",
  previous: "Previous passage",
  next: "Next passage",
  play: "Play",
  pause: "Pause",
  uncertainWord: "Uncertain word. Listen before approving.",
  readingSpeed: "{value} characters per second, limit {limit}",
  tooFast: "Too fast",
  tooLoud: "Too loud",
  review: { pending: "Pending", reviewed: "Reviewed", approved: "Approved", outdated: "Outdated" },
};

const Context = createContext<UiText>(ptBR);
export const useUiText = () => useContext(Context);
export function UiTextProvider({ text, children }: { text: UiText; children: ReactNode }) {
  return <Context.Provider value={text}>{children}</Context.Provider>;
}

/** Puts values in the places marked `{name}`. A place without a value is a mistake in the code, so it stays visible. */
export const fill = (text: string, values: Record<string, string | number>) =>
  text.replace(/\{(\w+)\}/g, (place, name: string) => (name in values ? String(values[name]) : place));
