# Phase 1: Design system (v0.1.0)

**Finished on 2026-12-25.** What stayed open: the picture of the states waits for approval ([#15](https://github.com/LuisPeixoto/cuebrook/issues/15)), and
nobody who uses a screen reader every day has tried it ([#14](https://github.com/LuisPeixoto/cuebrook/issues/14)).

**Goal.** Every screen of the product is built from one kit, and the kit exists before the first feature. The app opens on the three systems, changes theme, scale, contrast, motion and language, and remembers it.

**Depends on.** Nothing.

## What ships

- **The reference inside the repository**: every approved screen as a picture and as a page you can click through, in `design/screens/`.
- **Tokens** in `design-system/tokens.json`, written to CSS, with the contrast of each pair checked in both themes.
- **The kit**, `@cuebrook/ui`: forty-one components in React, from the button to the timeline, the transcript row and the subtitle row.
- **Text catalogues**: `pt-BR` and `en`, with no sentence in the code and a test that both have the same keys.
- **The app shell** in Tauri: window, menu that collapses, status of privacy, and the settings of appearance, saved safely.
- **Lints that fail the build**: a colour, size or radius that is not a token; a sentence outside the catalogues; a component without an example.
- **The app measures itself**: it opens every view at several sizes inside the real webview of each system and reports what is cut or outside.

<!-- plan:start -->
## Screens

5 new, 0 that grow. Each one follows its picture in `design/screens/`.

| Screen |  | Delivers in this phase | Requirements |
|---|---|---|---|
| [Component gallery](../../design/screens/component-gallery.webp) | New | Every component of the kit, live, in both themes and at every text size | PLT-002, UIX-001, UIX-013, UIX-016, UIX-022, UIX-024 |
| [Settings: general and appearance](../../design/screens/settings-general.webp) | New | Theme, scale, contrast, motion and language, kept between sessions | PLT-002, UIX-012, UIX-013, UIX-014, UIX-016, UIX-022, UIX-023, UIX-024, UIX-025 |
| [Editor in a small window](../../design/screens/small-window.webp) | New | Collapsing menu, stacked panels and text scaling in the frame of every screen | UIX-014, UIX-016, UIX-023 |
| [About and licences](../../design/screens/settings-about.webp) | New | Version, source code and components | PLT-001 |
| [Install](../../design/screens/install.webp) | New | Test installers for the three systems | PLT-003, PLT-004, PLT-006 |

## Features

15 requirements.

### Platform and architecture

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| PLT-001 | Build the app with Rust + Tauri, and the interface with React + TypeScript | Must | [About and licences](../../design/screens/settings-about.webp) |
| PLT-002 | Offer a modern, elegant, responsive and professional interface | Must | [Component gallery](../../design/screens/component-gallery.webp), [Settings: general and appearance](../../design/screens/settings-general.webp) |
| PLT-003 | Run on Windows 10 and 11 | Must | [Install](../../design/screens/install.webp) |
| PLT-004 | Run on macOS with Apple silicon | Must | [Install](../../design/screens/install.webp) |
| PLT-006 | Run on the main Linux distributions | Must | [Install](../../design/screens/install.webp) |

### Interface and experience

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| UIX-001 | Have a visual identity of its own and a premium finish | Must | [Component gallery](../../design/screens/component-gallery.webp) |
| UIX-012 | Offer a settings screen | Must | [Settings: general and appearance](../../design/screens/settings-general.webp) |
| UIX-013 | Offer dark and light themes | Must | [Component gallery](../../design/screens/component-gallery.webp), [Settings: general and appearance](../../design/screens/settings-general.webp) |
| UIX-014 | Adapt the interface to the size of the window | Must | [Settings: general and appearance](../../design/screens/settings-general.webp), [Editor in a small window](../../design/screens/small-window.webp) |
| UIX-016 | Resize panels | Must | [Component gallery](../../design/screens/component-gallery.webp), [Settings: general and appearance](../../design/screens/settings-general.webp), [Editor in a small window](../../design/screens/small-window.webp) |
| UIX-022 | Be accessible | Must | [Component gallery](../../design/screens/component-gallery.webp), [Settings: general and appearance](../../design/screens/settings-general.webp) |
| UIX-023 | Support different screen scales | Must | [Settings: general and appearance](../../design/screens/settings-general.webp), [Editor in a small window](../../design/screens/small-window.webp) |
| UIX-024 | Use discreet and fluid animations | Should | [Component gallery](../../design/screens/component-gallery.webp), [Settings: general and appearance](../../design/screens/settings-general.webp) |
| UIX-025 | Ship the interface in Brazilian Portuguese, with texts ready for other languages | Must | [Settings: general and appearance](../../design/screens/settings-general.webp) |

### Quality

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| QUA-013 | Test on Windows, macOS and Linux | Must | n/a |
<!-- plan:end -->

## Branches, in order

1. `docs/project-setup`, `docs/design-reference`, `docs/roadmap`, `chore/workspace`
2. `ci/workflows`
3. `feat/design-system`
4. `feat/text-catalogues`, merged with the kit and the shell
5. `feat/desktop-shell`
6. `feat/appearance-settings`, merged with the shell
7. `test/self-check`, merged with the shell
8. `test/access`: axe on every component, in both themes, and a run with the keyboard alone
9. `test/likeness`, merged with `test/access`: the kit beside the reference, with the differences accepted by name
10. `design/states`: hover, focus, loading, empty, error and disabled states of each component, drawn and approved
11. `ci/installers` and `docs/screenshots-0.1.0`
12. `release/0.1.0`

## Windows, macOS and Linux

| System | What needs care |
|---|---|
| Windows | WebView2; scaling at 125% and 150%; high contrast mode |
| macOS | WKWebView; ⌘ in shortcuts; reduced motion of the system |
| Linux | WebKitGTK; the font comes in the package; Wayland and X11 |

## Done when

- The component gallery shows every component in both themes, at four text sizes and in both languages, with no cut or overlapping text, on the three systems.
- Theme, scale, contrast, motion and language survive a restart, and a damaged settings file is reported instead of hidden.
- Everything in the app can be done with the keyboard, and axe finds no fault.
- The build fails when someone writes a colour or a sentence by hand; this was proven by breaking it on purpose.
- Test installers open on Windows, macOS and Linux.

## Risks

| Risk | Answer |
|---|---|
| Three webviews draw the same page differently | Only features present in all three, native controls restyled by the kit, and a measurement inside each webview on every push |
| The kit grows by copies | A component enters only with an example, its rules and a second use |
