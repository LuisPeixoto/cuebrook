import type { LibraryEvent } from "./library.ts";
import type { Automation, Offer, Plugin, PluginLibrary, UpdatesView } from "./plugins.ts";
import { presets } from "./treatment.ts";

const nothing = { texts: false, output: false, internet: false, sound: false };
const plugin = (part: Partial<Plugin> & Pick<Plugin, "id" | "name" | "kinds">): Plugin => ({
  description: "",
  version: "1.0.0",
  cuebrook: "1.0.0",
  author: "",
  needs: [],
  hosts: [],
  key: null,
  formats: [],
  models: [],
  on: true,
  allowed: { ...nothing, ...Object.fromEntries((part.needs ?? []).map((need) => [need, true])) },
  signer: "a",
  fits: true,
  trouble: null,
  hasKey: false,
  ...part,
});

/** The plugins of the approved picture. */
export function samplePlugins(empty: boolean, start: number, tell: (event: LibraryEvent) => void): PluginLibrary {
  let plugins: Plugin[] = empty
    ? []
    : [
        plugin({
          id: "com.example.final-cut",
          name: "Exportar para Final Cut",
          description: "Marcadores e legendas em XML",
          version: "1.4.0",
          author: "Estúdio Margem",
          kinds: ["export"],
          needs: ["texts", "output"],
          formats: [{ id: "fcpxml", name: "Final Cut Pro (FCPXML)", extension: "fcpxml" }],
        }),
        plugin({
          id: "com.example.radio-am",
          name: "Transcrição de rádio AM",
          description: "Modelo próprio para áudio de rádio",
          version: "0.9.2",
          kinds: ["transcription", "model"],
          needs: ["sound"],
          models: ["models/radio.bin"],
        }),
        plugin({
          id: "com.example.tmx",
          name: "Memória de tradução TMX",
          description: "Reaproveita traduções anteriores",
          version: "2.1.0",
          kinds: ["translation"],
          needs: ["texts"],
        }),
        plugin({
          id: "com.example.wind",
          name: "Redutor de sopro",
          description: "Remove vento e sopro de microfone",
          version: "1.0.3",
          kinds: ["audio"],
          needs: ["sound"],
        }),
        plugin({
          id: "com.example.conference",
          name: "Falantes em conferência",
          description: "Até 20 vozes",
          version: "0.7.0",
          cuebrook: "2.0.0",
          kinds: ["speakers"],
          needs: ["sound"],
          on: false,
          fits: false,
          allowed: nothing,
        }),
        plugin({
          id: "com.example.radio-summary",
          name: "Resumo para rádio",
          description: "Texto pronto para locução",
          version: "1.2.1",
          kinds: ["ai", "provider"],
          needs: ["texts", "internet"],
          hosts: ["api.example.com"],
          key: "Chave da Example",
          on: false,
          signer: null,
          trouble: { at: start - 3 * 3_600_000, why: "it ended without an answer", off: true },
        }),
      ];
  let offers: Offer[] | null = empty
    ? null
    : [
        { ...plugins[0], version: "1.5.0", size: 210_000 },
        {
          id: "com.example.avid",
          name: "Exportar para Avid",
          description: "Marcadores em texto",
          version: "1.0.0",
          cuebrook: "1.0.0",
          author: "Estúdio Margem",
          kinds: ["export"],
          size: 180_000,
        },
      ];
  let automation: Automation = {
    api: !empty,
    port: 8734,
    project: "Entrada",
    person: "Falante",
    hasPassword: !empty,
    problem: null,
    watchProblem: null,
    watch: {
      on: !empty,
      folder: empty ? null : "/Volumes/Edicao/Entrada",
      project: null,
      language: null,
      translate: [],
      speakers: false,
      treatment: empty ? null : presets.outdoor,
    },
    command: { path: "/usr/local/bin/cuebrook", installed: !empty, found: true },
  };
  const component = (id: string, name: string, installed: string, available: string | null = null) => ({
    id,
    name,
    installed,
    available,
    size: available ? 4_200_000 : 0,
    ready: false,
  });
  let updates: UpdatesView = {
    signed: !empty,
    plan: { look: true, components: false, channel: "stable" },
    looked: empty ? null : start - 3_600_000,
    app: empty
      ? null
      : {
          version: "1.1.0",
          notes: {
            "pt-BR":
              "Novidades: exportação em lote mais rápida, novas vozes para dublagem e correções no alinhamento de palavras.",
            en: "New: faster batch export, more voices for dubbing, and fixes in the times of words.",
          },
          size: 86_000_000,
          ready: true,
          waiting: false,
        },
    components: [
      component("whisper", "whisper.cpp", "1.9.6", empty ? null : "1.9.7"),
      component("llama", "llama.cpp", "1.2.0"),
      component("sherpa", "sherpa-onnx", "2.0.4"),
      component("ffmpeg", "FFmpeg", "9.0.3"),
      component("geopolitics", "geopolitics", "2026-12-27", empty ? null : "2027-01-15"),
    ],
  };
  const set = async (id: string, part: Partial<Plugin>) => {
    plugins = plugins.map((one) => (one.id === id ? { ...one, ...part } : one));
    tell({ kind: "models" });
  };
  return {
    readPlugins: async () => plugins,
    installPlugin: async () => null,
    turnPlugin: (id, on) => set(id, { on, ...(on ? { trouble: null } : {}) }),
    allowPlugin: (id, allowed) => set(id, { allowed }),
    async removePlugin(id) {
      plugins = plugins.filter((one) => one.id !== id);
      tell({ kind: "models" });
    },
    setPluginKey: (id, key) => set(id, { hasKey: !!key }),
    async readOffers(ask) {
      if (ask) offers ??= [];
      return offers;
    },
    async bringPlugin(id) {
      const offer = offers!.find((one) => one.id === id)!;
      if (plugins.some((one) => one.id === id)) await set(id, { version: offer.version });
      else plugins = [...plugins, plugin({ ...offer, needs: ["texts", "output"], on: false, allowed: nothing })];
      tell({ kind: "models" });
      return plugins.find((one) => one.id === id)!;
    },
    exportWithPlugin: async (_, __, exports) => exports.map((_, at) => `Entrevista ${at + 1}.fcpxml`),
    readAutomation: async () => automation,
    async setAutomation(plan) {
      automation = { ...automation, ...plan, hasPassword: automation.hasPassword || plan.api };
    },
    async chooseWatchedFolder() {
      automation = { ...automation, watch: { ...automation.watch, folder: "/Volumes/Edicao/Entrada" } };
      return true;
    },
    renewPassword: async () => {},
    readPassword: async () => "an-example-and-not-a-password",
    async setCommand(installed) {
      automation = { ...automation, command: { ...automation.command, installed } };
    },
    openPage: async () => {},
    readLicence: async () => "MIT License\n\nCopyright (c) 2026\n\nPermission is hereby granted, free of charge…",
    readUpdates: async () => updates,
    readLeaving: async () => ({
      parts: { projects: 4.2e9, choices: 12e6, models: 14.6e9, rest: 4.8e9 },
      home: "/Users/helena/Library/Application Support/Cuebrook",
      backup: empty ? null : "/Volumes/Backup/Cuebrook",
      itself: !empty,
      system: "macos",
    }),
    uninstall: async () => {},
    async lookForUpdates() {
      updates = { ...updates, looked: Date.now() };
      tell({ kind: "updates" });
    },
    async setUpdatePlan(plan) {
      updates = { ...updates, plan };
    },
    async bringUpdate() {
      updates = { ...updates, app: updates.app && { ...updates.app, ready: true } };
    },
    async bringComponent(id) {
      updates = {
        ...updates,
        components: updates.components.map((one) =>
          one.id === id ? { ...one, installed: one.available!, available: null, ready: true } : one,
        ),
      };
    },
    async installUpdate(_, on) {
      updates = { ...updates, app: updates.app && { ...updates.app, waiting: on } };
    },
  };
}
