import { fill, Panel } from "@cuebrook/ui";
import { examples } from "@cuebrook/ui/gallery";
import { Ready } from "../App.tsx";
import { useText } from "../lib/i18n/index.tsx";

/** The kit, live. Its rules are written for who builds the app, in the language of the repository. */
export default function Components() {
  const text = useText();
  return (
    <>
      <p className="quiet">{fill(text.components.description, { count: examples.length })}</p>
      {examples.map(({ name, summary, rules, Demo }) => (
        <Panel key={name} title={name}>
          <p lang="en">{summary}</p>
          <div className="example">
            <Demo />
          </div>
          <details>
            <summary>{text.components.rules}</summary>
            <ul lang="en">
              {rules.map((rule) => (
                <li key={rule}>{rule}</li>
              ))}
            </ul>
          </details>
        </Panel>
      ))}
      <Ready />
    </>
  );
}
