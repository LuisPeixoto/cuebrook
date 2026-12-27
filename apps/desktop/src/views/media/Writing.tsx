import { TextArea } from "@cuebrook/ui";
import { useEffect, useRef, useState } from "react";

/** A pause this long saves what was typed. The app can be killed in the middle, and this is the most that is lost. */
const PAUSE = 2_500;

/** The field of a passage. It saves by itself, and says when the person leaves. */
export function Writing(props: {
  label: string;
  text: string;
  lang?: string;
  onSave: (text: string) => void;
  onLeave: () => void;
  /** Where the cursor is, for who cuts the passage there. */ onPlace?: (at: number) => void;
}) {
  const { label, text, lang, onSave, onLeave, onPlace } = props;
  const [draft, setDraft] = useState(text);
  const saved = useRef(text);
  const latest = useRef({ draft, onSave });
  useEffect(() => {
    latest.current = { draft, onSave };
  });
  const save = () => {
    const { draft, onSave } = latest.current;
    if (draft === saved.current) return;
    saved.current = draft;
    onSave(draft);
  };
  useEffect(() => {
    if (draft === saved.current) return;
    const timer = setTimeout(save, PAUSE);
    return () => clearTimeout(timer);
  }, [draft]);
  // Another page or another passage takes this one away without a blur.
  useEffect(() => save, []);
  return (
    <TextArea
      label={label}
      hideLabel
      autoFocus
      lang={lang}
      dir="auto"
      rows={Math.max(2, Math.ceil(draft.length / 48))}
      value={draft}
      onChange={(event) => setDraft(event.target.value)}
      onSelect={(event) => onPlace?.(event.currentTarget.selectionStart)}
      onBlur={save}
      onKeyDown={(event) => {
        // While a letter is being composed, these keys belong to the keyboard of the system.
        if (event.nativeEvent.isComposing) return;
        if (event.key === "Escape" || (event.key === "Enter" && (event.ctrlKey || event.metaKey))) {
          // With Ctrl or ⌘, the key goes on: it approves the passage and opens the next one.
          if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
          }
          save();
          onLeave();
        }
      }}
    />
  );
}
