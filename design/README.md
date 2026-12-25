# Design

The approved reference. [How it is followed](../docs/design-system.md), and [which screen arrives when](../docs/screens.md).

- `screens/`: each screen as a picture (`.webp`) and as a page (`.html`) with working links. Start at `screens/home.html`.
- `screens.json`: title, requirements and what each screen delivers in each phase. The tables in `docs/` are written from it.
- `states/`: hover, focus, pressed, disabled, busy, loading, empty and failed. Written by `npm run states -w @cuebrook/ui`.
- `brand/`: the symbol for light, dark and coloured grounds, in one ink, and the icon of the app.
- `fonts/`: Archivo, for the pages.

The symbol is a pair of quote marks: the first is the speech, the second the same speech in another language. Leave free around it the width of half a mark.
Never turn it, part it or give it a shadow.
