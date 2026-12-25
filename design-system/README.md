# @cuebrook/ui

The kit every screen of Cuebrook is built with. The rules are in the [design system contract](../docs/design-system.md).

```tsx
import "@cuebrook/ui/styles.css";
import { AppShell, Button } from "@cuebrook/ui";
```

The root element carries `class="cb"` and `data-theme="light"` or `"dark"`. The sentences of the kit come from `UiTextProvider`.

| Command | What it does |
|---|---|
| `npm run dev` | Opens the gallery at `localhost:5210`. With `?screen`, the transcript editor built with the kit |
| `npm run check` | Checks `tokens.css`, the contrast of every pair and the types |
| `npm run tokens` | Writes `src/tokens.css` from `tokens.json` |

- `tokens.json`: the source of colours, letters, measures and shadow.
- `src/`: `core`, `controls`, `layout`, `feedback`, `media`, `icons` and `text`.
- `gallery/examples.tsx`: a live example, the rules and the code of each component. A new component enters here too.
- `fonts/`: Archivo, under the SIL Open Font License (`OFL.txt`).
