# Phase 4: Translation (v0.4.0)

**Goal.** The same interview is read in five languages, with names, terms and times kept, and without sending a word outside unless the user asks.

**Depends on.** Phase 3.

## What ships

- **One contract for translation**, met by local models and by providers.
- **Local translation** with MADLAD-400, plus a local language model for context; NLLB and SeamlessM4T as options with their non-commercial notice.
- **Context**: sentences before and after go with each passage; tone and literalness are choices.
- **Brazilian and European Portuguese** as separate languages.
- **Glossaries** shared by all languages, with rules: translate, keep, preferred spelling.
- **Outdated and locked passages**: editing the original marks the translation; reviewed text is never overwritten.
- **Several versions** of a translation, and an engine for each step of the project.
- **Chained tasks** from import to export, and **spending limits** by provider.

<!-- plan:start -->
## Screens

7 new, 12 that grow. Each one follows its picture in `design/screens/`.

| Screen |  | Delivers in this phase | Requirements |
|---|---|---|---|
| [Project](../../design/screens/project.webp) | Grows | Linked translations and languages | MUL-001, PRJ-005 |
| [Project settings](../../design/screens/project-settings.webp) | Grows | Engine for each step and consistent terms | TRD-025, MOD-029 |
| [Open subtitles](../../design/screens/import-subtitles.webp) | New | Subtitles as a source for translation, with their times | TRD-012, MUL-003 |
| [New transcription](../../design/screens/new-transcription.webp) | Grows | Steps chained into one task | TAR-022 |
| [New translation](../../design/screens/new-translation.webp) | New | Languages, engine, tone, literalness, glossaries and what would be sent | PLT-018, TRD-001, TRD-002, TRD-003, TRD-004, TRD-005, TRD-006, TRD-007, TRD-008, TRD-009, TRD-010, TRD-011, TRD-013, TRD-014, TRD-015, TRD-017, TRD-018, TRD-019, TRD-020, TRD-024, TRD-025, TRD-026, TRD-032, MUL-002, MUL-008 |
| [Translation editor](../../design/screens/translation-editor.webp) | New | Original and translation, versions, context and outdated passages | TRD-010, TRD-012, TRD-014, TRD-015, TRD-016, TRD-017, TRD-018, TRD-023, TRD-024, TRD-028, TRD-030, TRD-031, TRD-032, MUL-003 |
| [Languages](../../design/screens/languages.webp) | New | One track per language, sharing times and glossary | TRD-013, TRD-028, MUL-001, MUL-002, MUL-003, MUL-008, EXP-013 |
| [Compare translations](../../design/screens/compare-translations.webp) | New | Original against translation, and an engine for each step | TRD-023, MOD-029 |
| [Glossaries](../../design/screens/glossaries.webp) | New | Terms, rules and import, shared by every language | TRD-017, TRD-018, TRD-025, TRD-026, MUL-008 |
| [Subtitle editor](../../design/screens/subtitle-editor.webp) | New | Subtitles that keep the times of the original | MUL-003 |
| [Export](../../design/screens/export.webp) | Grows | Translation alone or beside the original | EXP-013, EXP-014 |
| [Models](../../design/screens/models.webp) | Grows | Translation models | TRD-002, TRD-003, TRD-004, TRD-005 |
| [Performance](../../design/screens/benchmark.webp) | Grows | Translation quality | QUA-017 |
| [Providers](../../design/screens/providers.webp) | Grows | Spending limits, usage and an engine for each step | TRD-006, TRD-007, TRD-008, TRD-009, MOD-026, MOD-027, MOD-028, MOD-029 |
| [Tasks](../../design/screens/tasks.webp) | Grows | Chained steps | TAR-022 |
| [History](../../design/screens/history.webp) | Grows | Translations | PRJ-008 |
| [Settings: performance](../../design/screens/settings-performance.webp) | Grows | Keeping the computer awake | TAR-023 |
| [Warnings and confirmations](../../design/screens/dialogs.webp) | Grows | Non-commercial licences | TRD-003, TRD-005 |
| [Notifications](../../design/screens/notifications.webp) | Grows | Spending limits close to the end | MOD-026 |

## Features

44 requirements.

### Platform and architecture

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| PLT-018 | Define one internal contract for translation, met by local models and external APIs | Must | [New translation](../../design/screens/new-translation.webp) |

### Translation

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| TRD-001 | Translate with free models that run locally | Must | [New translation](../../design/screens/new-translation.webp) |
| TRD-002 | Use translation models from Hugging Face | Must | [New translation](../../design/screens/new-translation.webp), [Models](../../design/screens/models.webp) |
| TRD-003 | Offer NLLB, with a notice of its non-commercial licence | Should | [New translation](../../design/screens/new-translation.webp), [Models](../../design/screens/models.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |
| TRD-004 | Offer MADLAD-400 | Must | [New translation](../../design/screens/new-translation.webp), [Models](../../design/screens/models.webp) |
| TRD-005 | Offer SeamlessM4T, with a notice of its non-commercial licence | Could | [New translation](../../design/screens/new-translation.webp), [Models](../../design/screens/models.webp), [Warnings and confirmations](../../design/screens/dialogs.webp) |
| TRD-006 | Support the OpenAI APIs | Must | [New translation](../../design/screens/new-translation.webp), [Providers](../../design/screens/providers.webp) |
| TRD-007 | Support the Google APIs | Should | [New translation](../../design/screens/new-translation.webp), [Providers](../../design/screens/providers.webp) |
| TRD-008 | Support the DeepL API | Must | [New translation](../../design/screens/new-translation.webp), [Providers](../../design/screens/providers.webp) |
| TRD-009 | Accept other compatible providers | Should | [New translation](../../design/screens/new-translation.webp), [Providers](../../design/screens/providers.webp) |
| TRD-010 | Translate the whole transcript | Must | [New translation](../../design/screens/new-translation.webp), [Translation editor](../../design/screens/translation-editor.webp) |
| TRD-011 | Translate audio straight into another language, when the model allows it | Should | [New translation](../../design/screens/new-translation.webp) |
| TRD-012 | Keep the original timestamps in the translation | Must | [Open subtitles](../../design/screens/import-subtitles.webp), [Translation editor](../../design/screens/translation-editor.webp) |
| TRD-013 | Translate between many languages | Must | [New translation](../../design/screens/new-translation.webp), [Languages](../../design/screens/languages.webp) |
| TRD-014 | Translate into Brazilian Portuguese | Must | [New translation](../../design/screens/new-translation.webp), [Translation editor](../../design/screens/translation-editor.webp) |
| TRD-015 | Tell Brazilian Portuguese from European Portuguese | Must | [New translation](../../design/screens/new-translation.webp), [Translation editor](../../design/screens/translation-editor.webp) |
| TRD-016 | Translate in context, looking at the sentences before and after | Must | [Translation editor](../../design/screens/translation-editor.webp) |
| TRD-017 | Keep the names of people, companies, organisations, cities and countries | Must | [New translation](../../design/screens/new-translation.webp), [Translation editor](../../design/screens/translation-editor.webp), [Glossaries](../../design/screens/glossaries.webp) |
| TRD-018 | Keep technical terms and specific expressions | Must | [New translation](../../design/screens/new-translation.webp), [Translation editor](../../design/screens/translation-editor.webp), [Glossaries](../../design/screens/glossaries.webp) |
| TRD-019 | Choose a formal, informal, technical or natural translation | Should | [New translation](../../design/screens/new-translation.webp) |
| TRD-020 | Set how literal the translation is | Should | [New translation](../../design/screens/new-translation.webp) |
| TRD-023 | Compare the original text with the translation | Must | [Translation editor](../../design/screens/translation-editor.webp), [Compare translations](../../design/screens/compare-translations.webp) |
| TRD-024 | Translate only the selected passages | Must | [New translation](../../design/screens/new-translation.webp), [Translation editor](../../design/screens/translation-editor.webp) |
| TRD-025 | Keep terms consistent across the whole project | Must | [Project settings](../../design/screens/project-settings.webp), [New translation](../../design/screens/new-translation.webp), [Glossaries](../../design/screens/glossaries.webp) |
| TRD-026 | Use custom glossaries | Must | [New translation](../../design/screens/new-translation.webp), [Glossaries](../../design/screens/glossaries.webp) |
| TRD-028 | Keep several translations of the same content | Should | [Translation editor](../../design/screens/translation-editor.webp), [Languages](../../design/screens/languages.webp) |
| TRD-030 | Avoid literal translation that changes the meaning, the intent or the terms of the speaker | Must | [Translation editor](../../design/screens/translation-editor.webp) |
| TRD-031 | Mark a translation as outdated when its original passage was edited afterwards | Must | [Translation editor](../../design/screens/translation-editor.webp) |
| TRD-032 | Lock reviewed segments, so a new translation does not overwrite them | Should | [New translation](../../design/screens/new-translation.webp), [Translation editor](../../design/screens/translation-editor.webp) |

### Models and providers

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| MOD-026 | Track usage | Should | [Providers](../../design/screens/providers.webp), [Notifications](../../design/screens/notifications.webp) |
| MOD-027 | Set spending limits | Should | [Providers](../../design/screens/providers.webp) |
| MOD-028 | Switch between providers automatically, when configured | Could | [Providers](../../design/screens/providers.webp) |
| MOD-029 | Use different providers for transcription, translation and review | Must | [Project settings](../../design/screens/project-settings.webp), [Compare translations](../../design/screens/compare-translations.webp), [Providers](../../design/screens/providers.webp) |

### Tasks

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| TAR-022 | Chain steps: import, transcribe, translate, subtitle and export in one task | Should | [New transcription](../../design/screens/new-transcription.webp), [Tasks](../../design/screens/tasks.webp) |
| TAR-023 | Keep the computer awake while processing, if the user allows it | Should | [Settings: performance](../../design/screens/settings-performance.webp) |

### Multilingual projects

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| MUL-001 | Keep a translation, subtitles and an export file for each language | Must | [Project](../../design/screens/project.webp), [Languages](../../design/screens/languages.webp) |
| MUL-002 | Translate into several languages in one task | Must | [New translation](../../design/screens/new-translation.webp), [Languages](../../design/screens/languages.webp) |
| MUL-003 | Keep timestamps across languages | Must | [Open subtitles](../../design/screens/import-subtitles.webp), [Translation editor](../../design/screens/translation-editor.webp), [Languages](../../design/screens/languages.webp), [Subtitle editor](../../design/screens/subtitle-editor.webp) |
| MUL-008 | Share the glossary between translations | Must | [New translation](../../design/screens/new-translation.webp), [Languages](../../design/screens/languages.webp), [Glossaries](../../design/screens/glossaries.webp) |

### Projects and history

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| PRJ-005 | Link translations to the original file | Must | [Project](../../design/screens/project.webp) |
| PRJ-008 | Keep a history of translations | Must | [History](../../design/screens/history.webp) |

### Export and integration

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| EXP-013 | Export only the translation | Must | [Languages](../../design/screens/languages.webp), [Export](../../design/screens/export.webp) |
| EXP-014 | Export original and translation together | Must | [Export](../../design/screens/export.webp) |

### Quality

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| QUA-017 | Measure translation quality on a fixed set, with care for names, numbers and negations | Must | [Performance](../../design/screens/benchmark.webp) |
<!-- plan:end -->

## Branches, in order

1. `docs/adr-local-translation`: MADLAD-400 and a local language model measured side by side
2. `feat/translation-contract`
3. `feat/madlad`
4. `feat/local-language-model`
5. `feat/translation-providers`
6. `feat/context-window`
7. `feat/glossaries`
8. `feat/outdated-and-locked`
9. `feat/translation-versions`
10. `feat/spending-limits`
11. `feat/chained-tasks`
12. `feat/non-commercial-models`
13. `feat/new-translation-screen`
14. `feat/translation-editor-first-version`
15. `feat/languages-screen`
16. `feat/glossaries-screen`
17. `feat/open-subtitles-as-source`
18. `test/translation-reference`: names, numbers and negations
19. `test/hostile-text`: speech that tries to give orders to the model
20. `docs/guides-translation`
21. `release/0.4.0`

## Windows, macOS and Linux

| System | What needs care |
|---|---|
| Windows | Same engine processes of phase 3 |
| macOS | Same engine processes of phase 3 |
| Linux | Fonts of the system for Arabic, Chinese and Cyrillic checked on a clean installation |

## Done when

- One transcript is translated into five languages in one task, with the same times and every glossary term respected or listed as an exception.
- Changing a sentence of the original marks its translation as outdated in every language, and only that one.
- On the reference set, no name, number or negation is lost by the default engine; each failure is listed.
- A sentence in the audio that gives orders to the model is translated as text and changes nothing else.

## Risks

| Risk | Answer |
|---|---|
| Models that translate one sentence at a time miss the context | The decision between engines is made by measurement, in the first branch of the phase |
| Licences that forbid commercial use | Never the default, a notice before the download and another before exporting |
