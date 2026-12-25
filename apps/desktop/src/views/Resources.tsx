import { fill, Panel, Progress } from "@cuebrook/ui";
import { useEffect, useState } from "react";
import { useText } from "../lib/i18n/index.tsx";
import type { Hardware } from "../lib/library.ts";
import { useDesk } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

/** The processor and the memory of the whole computer, looked at every two seconds while this is on screen. */
export function Resources() {
  const t = useText().task;
  const words = useWords();
  const { library } = useDesk();
  const [hardware, setHardware] = useState<Hardware | null>(null);
  useEffect(() => {
    const look = () => void library.readHardware().then(setHardware, () => {});
    look();
    const timer = setInterval(look, 2000);
    return () => clearInterval(timer);
  }, [library]);
  const used = hardware ? hardware.memory - hardware.freeMemory : 0;
  return (
    <Panel title={t.resources}>
      <Progress tone="info" size="sm" label={t.processor} value={hardware?.busy ?? 0} />
      <Progress
        tone="info"
        size="sm"
        label={t.memory}
        value={hardware ? (used / hardware.memory) * 100 : 0}
        detail={hardware && fill(t.memoryOf, { used: words.size(used), total: words.size(hardware.memory) })}
      />
    </Panel>
  );
}
