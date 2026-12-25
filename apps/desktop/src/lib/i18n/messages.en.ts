import type { Messages } from "./index.tsx";

export const en: Messages = {
  nav: { settings: "Settings" },
  sections: { general: "General and appearance", components: "Components", about: "About and licences" },
  sectionsLabel: "Sections of the settings",
  general: {
    theme: "Theme",
    themes: { system: "Follow the system", light: "Light", dark: "Dark" },
    sizeAndMotion: "Size and motion",
    text: "Interface size",
    texts: { small: "Smaller", normal: "Normal", large: "Larger", huge: "Huge" },
    reduceMotion: "Reduce animations",
    reduceMotionHint: "When off, follows the option of the system",
    highContrast: "High contrast",
    highContrastHint: "Stronger lines and supporting text",
    languageAndRegion: "Language",
    language: "Interface language",
    languages: { "pt-BR": "Português do Brasil", en: "English" },
    restore: "Restore defaults",
  },
  components: {
    description: "{count} components. Every screen of Cuebrook is built with nothing else.",
    rules: "Rules",
  },
  about: {
    version: "Version {version}",
    tagline: "Speech into text, text into any language. All on your computer.",
    openSource: "Open-source software, MIT licence",
    source: "Source code",
    builtWith: "Built with",
    component: "Component",
    role: "Role",
    licence: "Licence",
    roles: { tauri: "Desktop app", react: "Interface", archivo: "Letters of the interface" },
  },
  problems: {
    load: "Your settings could not be read",
    save: "Your settings could not be saved",
    loadHint: "Cuebrook opened with the defaults. The old file only changes when you choose something here.",
    saveHint: "The choice lasts until the app closes.",
    close: "Got it",
  },
};
