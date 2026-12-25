# Design system contract

Every screen of Cuebrook follows two references that live in this repository:

- **The approved screens**, in `design/screens/`: what each one looks like when the product is finished. [The index](screens.md) says when each arrives.
- **The kit**, in `design-system/`: the tokens and the components they are built with.

**They are followed strictly.** When a detail disagrees (a border, a space, a shortcut), the kit wins. When content or structure disagree, the
picture wins. What is in neither is drawn and approved before it is built.

## Before building a screen

1. Open its picture, and its page in a browser to measure and to copy the words.
2. Read what it delivers **in this phase**. What comes later is left out, not faked: no sample data, no button that does nothing.
3. Build it with components of `@cuebrook/ui` only.
4. Is something missing? Combine two components first. If a new one serves more than one screen, it enters the kit, with an example in
   `design-system/gallery/examples.tsx`, and only then is used.
5. Compare the app with the picture, in both themes, with the keyboard alone and in a window of 760 px.

`tools/check-ui.mjs` fails the build on a colour, a size or a radius that is not a token, on a sentence outside the catalogues and on a component
without an example.

## Principles

- **Speech is the centre.** The largest text on the screen is what was said. Buttons, menus and panels stay smaller.
- **Red is now.** `accent` marks the word being played, the position on the waveform, the current tab and the next step. If everything is red, nothing is now.
- **Nothing leaves without notice.** `PrivacyBadge` is always visible. Before anything is sent, the person sees what goes, what stays and the cost.
- **The original does not disappear.** Corrections, AI review and name changes show before and after, and can be undone.
- **Every colour has a pair.** Text, icon or position repeats what the colour says.

## Words

- Write like a colleague in the editing room: what happened, what is saved, what to do. *"O aplicativo fechou às 09:12. Os 41 minutos já transcritos estão salvos."*
- Buttons say what happens, with the amount when there is one: *"Transcrever 3 arquivos"*. Never "OK" or "Confirm".
- Only the first letter is a capital, in titles, buttons and tabs.
- The same words everywhere: *trecho, falante, legenda, faixa, provedor, neste computador*.
- Times with the hour: 00:14:32. Milliseconds only to edit: 00:14:32,480.
- The interface describes and never judges what someone said.

## Colours

Names say the function, so both themes work without changing code. The source is `design-system/tokens.json`.

- Grounds: `bg` for the window, `surface` for panels, `surface-selected` for the chosen row, `surface-sunken` for details.
- Text: `text` and `text-soft`. There is no third grey.
- Lines: `line` parts and outlines, as support only. `line-control` is the border of everything one fills in or marks.
- Action: `accent` on the main button, one per screen. Solid `text`, in black, on the action of a panel and on modes that are on.
- State: `positive`, `warning`, `negative`, `info`. `negative` is the same red as the action, so it always comes with an icon or words.
- Speakers: `speaker-1` to `speaker-6`, fixed for each person in the whole project. In tracks, the original uses 1 and the translation 2.
- `mark` is the highlighter: uncertain word, found passage, text that came in.
- Brand: `brand-signal` only on covers, in the logo and on the recording bar, with `brand-ink` on top. It is not the colour of buttons.

Contrast is checked in both themes each time the tokens are written: 4.5 to 1 for text, 3 to 1 for borders of controls and for the focus.

## Letters

- Archivo everywhere. Titles and the logo use weight 800 and width 110; everything else, the normal width.
- Speech uses `text-transcript`, 18 px. The smallest size is `text-caption`, 13 px; only the ruler of the timeline and the counter of a button use 12.
- Times and numbers use digits of the same width.
- The font ships with the app. It covers the languages of the Latin alphabet; Cyrillic, Arabic, Chinese and others use the font of the system.
- Arabic and Hebrew carry `dir="rtl"` on the passage itself. The screen does not turn.

## Space and shape

- Corners of 2 px on everything. Only the switch, the radio button and the recording dot are round.
- Panels are flat: `surface` with a thin line. `shadow-float` is only for what floats.
- 24 px around general screens, 18 px inside a project, 16 px between panels, 18 px inside them.
- Never a panel inside a panel, nor a coloured band on the side of a card.

## Structure of the screens

- **General screens**: open menu, `PageHeader`, panels.
- **Inside a project**: collapsed menu, `StepTabs` with the ten steps in a fixed order, the work in the middle and details on the right in a `SplitPane`.
- **Editors**: tools at the top, no title, and the `Timeline` fixed to the foot.
- **Narrow window**, under 1000 px: the menu collapses and panels stack. Editors turn their panels into tabs.

## States

The approved screens show everything at rest. The other states are in `design/states/`, [light](../design/states/components-light.webp) and
[dark](../design/states/components-dark.webp), and the kit draws them: a screen never invents its own.

| State | How it looks |
|---|---|
| Under the pointer | A darker border or a stronger fill; rows take `surface-sunken` |
| Keyboard focus | The outline of 3 px, always |
| Pressed | `surface-selected`, or a stronger fill |
| Disabled | Half as strong, and it says why nearby when that is not obvious |
| Busy | `busy` on the button: same place and words, a line moving at its foot, no second start |
| Loading | `Loading` after half a second, with the height of what is coming |
| Empty | `EmptyState` for a screen, one sentence for a list |
| Failed | `Notice` with what happened, what is saved and a way out; `error` in a field |

## Motion

- Buttons and switches 140 ms, progress bars 240 ms, curve `cubic-bezier(0.23, 1, 0.32, 1)`.
- Moving between passages, tabs or rows does not animate. Someone reviewing does it thousands of times.
- With reduced motion in the system or in the app, nothing moves.

## Keyboard and access

- Everything works without a mouse. Tab moves between controls and is never a shortcut for playback.
- Play is Ctrl Space; next passage, ⌘ ↓; approve and go on, ⌘ Enter. On Windows and Linux, ⌘ is Ctrl.
- The focus is an outline of 3 px in `focus`.
- An icon without text always has a name that is read aloud. No emoji.
- Progress and state are announced to screen readers.

## Choices of the user

On the root element: `data-theme` (light, dark), `data-text` (small, normal, large, huge), `data-contrast` (high) and `data-motion` (reduced).
