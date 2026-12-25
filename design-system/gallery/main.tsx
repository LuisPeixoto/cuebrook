import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "../src/styles.css";
import { Button, Logo, Segmented } from "../src";
import { Editor, examples } from "./examples";
import { States } from "./states";

const q = new URLSearchParams(location.search);
function Gallery() {
  const [theme, setTheme] = useState(q.get("theme") ?? "light");
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  if (q.has("states")) return <States />;
  if (q.has("screen")) return <Editor />;
  return (
    <div className="cb" style={{ maxWidth: 1080, margin: "0 auto", padding: 32, display: "grid", gap: 40 }}>
      <header className="cb-row" style={{ justifyContent: "space-between" }}>
        <Logo size={40} />
        <div className="cb-row">
          <Button href="?screen">Ver o editor montado</Button>
          <Segmented
            label="Tema"
            options={[
              { value: "light", label: "Claro" },
              { value: "dark", label: "Escuro" },
            ]}
            value={theme}
            onChange={setTheme}
          />
        </div>
      </header>
      {examples.map((e) => (
        <section key={e.name} data-example={e.name} style={{ display: "grid", gap: 12 }}>
          <div>
            <h2 className="text-panel">{e.name}</h2>
            <p>{e.summary}</p>
          </div>
          <e.Demo />
          <ul style={{ margin: 0, paddingLeft: 18, color: "var(--text-soft)" }}>
            {e.rules.map((r) => (
              <li key={r}>{r}</li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Gallery />
  </StrictMode>,
);
