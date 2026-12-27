import { Button, fill, Notice, Progress } from "@cuebrook/ui";
import { useText } from "../lib/i18n/index.tsx";
import { useDesk, useRead } from "../lib/use-library.tsx";
import { useWords } from "../lib/words.ts";

/** What is missing to tell voices apart. Nothing is shown when the model is here. */
export function VoicesModel() {
  const t = useText().speakers;
  const words = useWords();
  const { library, run, live } = useDesk();
  const models = useRead((library) => library.readModels(), "models", "models").value;
  const model = models?.models.find((one) => one.kind === "voices");
  if (!models || !model || model.state === "installed") return null;
  if (model.arriving !== null)
    return <Progress label={t.gettingModel} value={((live.models[model.id] ?? model.arriving) / model.size) * 100} />;
  return (
    <Notice
      tone="info"
      title={t.modelTitle}
      actions={
        <Button variant="strong" disabled={models.offline} onClick={() => run(() => library.downloadModel(model.id))}>
          {t.getModel}
        </Button>
      }
    >
      {fill(t.modelBody, { size: words.size(model.size) })}
    </Notice>
  );
}
