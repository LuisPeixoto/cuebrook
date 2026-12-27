import { fill } from "@cuebrook/ui";
import { useText } from "./i18n/index.tsx";
import { isReady, modelOf, type Plugin, type PluginKind } from "./plugins.ts";
import { useRead } from "./use-library.tsx";

/** The plugins of a kind that can work now, and how each one is shown in a list of engines. */
export function usePlugins(kind: PluginKind) {
  const text = useText();
  const all = useRead((library) => library.readPlugins(), "plugins", "models").value;
  const ready = all?.filter((one) => isReady(one) && one.kinds.includes(kind)) ?? [];
  const isAway = (one?: Plugin) => !!one?.needs.includes("internet");
  return {
    ready,
    /** The plugin behind the name of a model, when there is one. */
    of: (model?: string | null) => ready.find((one) => modelOf(one) === model),
    isAway,
    options: ready.map((one) => ({
      value: modelOf(one),
      label: one.name,
      hint: isAway(one) ? fill(text.plugins.byPluginAway, { hosts: one.hosts.join(", ") }) : text.plugins.byPlugin,
    })),
  };
}
