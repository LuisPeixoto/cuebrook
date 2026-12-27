import { Button, DataTable, fill, Panel, ShortcutField, TextField } from "@cuebrook/ui";
import { useEffect, useState } from "react";
import { Ready } from "../App.tsx";
import { useKeyNames, useKeys, useSettings } from "../lib/desk-settings.tsx";
import { useText } from "../lib/i18n/index.tsx";
import { comboOf, conflictsOf, defaultKeys, drawKeys, groups, type Action } from "../lib/shortcuts.ts";

/** Every key of the app, and the way to change it. */
export function Shortcuts() {
  const text = useText();
  const t = text.shortcuts;
  const { settings, change } = useSettings();
  const keys = useKeys();
  const names = useKeyNames();
  const [recording, setRecording] = useState<Action | null>(null);
  const [wanted, setWanted] = useState("");
  const conflicts = conflictsOf(keys);
  useEffect(() => {
    if (!recording) return;
    const press = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (event.key === "Escape" || event.key === "Tab") return setRecording(null);
      const combo = comboOf(event);
      // A letter alone would act while someone writes.
      if (!combo || !/^(Mod|Ctrl|Alt)\+|^F\d+$/.test(combo)) return;
      const { [recording]: _, ...rest } = settings.keys ?? {};
      change({ keys: combo === defaultKeys[recording] ? rest : { ...rest, [recording]: combo } });
      setRecording(null);
    };
    const away = () => setRecording(null);
    addEventListener("keydown", press, true);
    addEventListener("blur", away);
    return () => {
      removeEventListener("keydown", press, true);
      removeEventListener("blur", away);
    };
  }, [recording, settings.keys, change]);
  const matches = (action: Action) => t.actions[action].toLowerCase().includes(wanted.trim().toLowerCase());
  const list = [names("playPause"), names("next"), names("approve")];
  return (
    <>
      <TextField
        label={t.search}
        hideLabel
        placeholder={t.search}
        value={wanted}
        onChange={(event) => setWanted(event.target.value)}
      />
      <div className="settings-pair">
        {(Object.keys(groups) as (keyof typeof groups)[]).map((group) => {
          const rows = (Object.keys(groups[group]) as Action[]).filter(matches);
          if (!rows.length) return null;
          return (
            <Panel key={group} title={t.groups[group]}>
              <DataTable
                caption={t.groups[group]}
                dense
                rows={rows}
                rowKey={(action) => action}
                columns={[
                  { id: "action", label: t.action, width: 56, render: (action) => t.actions[action] },
                  {
                    id: "keys",
                    label: t.keys,
                    width: 44,
                    render: (action) => {
                      const drawn = drawKeys(keys[action], t.space);
                      return (
                        <ShortcutField
                          label={t.actions[action]}
                          keys={
                            action === "speaker" && drawn.at(-1) === "1" ? [...drawn.slice(0, -1), t.toNine] : drawn
                          }
                          recording={recording === action}
                          prompt={t.prompt}
                          warn={conflicts.some((one) => one.action === action)}
                          onClick={() => setRecording(recording === action ? null : action)}
                        />
                      );
                    },
                  },
                ]}
              />
            </Panel>
          );
        })}
      </div>
      {conflicts.length > 0 && (
        <Panel title={t.conflict}>
          {conflicts.map((one) => (
            <div key={one.action} className="line">
              <p>
                {one.with === "system" || one.with === "writing"
                  ? fill(t[one.with], { action: t.actions[one.action] })
                  : fill(t.with, { action: t.actions[one.action], other: t.actions[one.with] })}
              </p>
              <Button onClick={() => setRecording(one.action)}>{t.change}</Button>
            </div>
          ))}
        </Panel>
      )}
      <p className="quiet text-small">
        {fill(t.note, { keys: fill(t.and, { list: list.slice(0, -1).join(", "), last: list.at(-1)! }) })}
      </p>
      <Ready />
    </>
  );
}
