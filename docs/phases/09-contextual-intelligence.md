# Phase 9: Contextual intelligence (v0.9.0)

**Goal.** The app understands the subject without ever taking a side: it knows names, offices and terms, proposes corrections, and always shows what was really said.

**Depends on.** Phase 8.

## What ships

- **Geopolitical glossary**: countries, offices with date and source, organisations, parties, armies, acronyms and preferred spellings.
- **Recognition in context** of people, places, quotes, questions and kinds of speech.
- **AI review** by suggestions, accepted or rejected one by one, in a layer of its own.
- **Analysis**: summary, titles, chapters, topics, quotes, minutes and notes, each linked to its audio.
- **Cross review** of translations by three models.
- **Library**: search by meaning in everything the user has transcribed.
- **The same voice recognised across files**, only when turned on.

<!-- plan:start -->
## Screens

2 new, 9 that grow. Each one follows its picture in `design/screens/`.

| Screen |  | Delivers in this phase | Requirements |
|---|---|---|---|
| [Project settings](../../design/screens/project-settings.webp) | Grows | Specialised vocabulary | GEO-012 |
| [Edit history](../../design/screens/edit-history.webp) | Grows | Verbatim and reviewed versions | IAP-016 |
| [Speakers](../../design/screens/speakers.webp) | Grows | The same voice recognised across files | FAL-017 |
| [Translation editor](../../design/screens/translation-editor.webp) | Grows | Idioms explained and adapted | TRD-027 |
| [Compare translations](../../design/screens/compare-translations.webp) | Grows | Cross review, grammar and consistency | TRD-021, TRD-022, DIF-002 |
| [Glossaries](../../design/screens/glossaries.webp) | Grows | Geopolitical glossary, offices with date and source, preferred spellings | GEO-001, GEO-002, GEO-003, GEO-004, GEO-005, GEO-006, GEO-007, GEO-008, GEO-009, GEO-011, GEO-012, GEO-016, GEO-019, GEO-020 |
| [Analysis](../../design/screens/analysis.webp) | New | Summary, titles, chapters, quotes, questions, minutes and notes, each linked to the audio | GEO-013, GEO-014, IAP-008, IAP-009, IAP-010, IAP-011, IAP-012, IAP-013, IAP-014, IAP-015, IAP-020, IAP-021 |
| [AI review](../../design/screens/ai-review.webp) | New | Suggestions one by one, in a layer that never touches the original | GEO-010, GEO-018, IAP-001, IAP-002, IAP-003, IAP-004, IAP-005, IAP-006, IAP-007, IAP-016, IAP-017, IAP-018, IAP-019, IAP-020 |
| [People and context](../../design/screens/context.webp) | Grows | Names, offices, organisations, quotes and kinds of speech | GEO-002, GEO-003, GEO-004, GEO-005, GEO-006, GEO-009, GEO-010, GEO-011, GEO-013, GEO-014, GEO-015, GEO-016, GEO-018 |
| [Library](../../design/screens/library.webp) | Grows | Search by meaning and themes of the collection | DIF-007, DIF-008 |
| [Live transcription: end](../../design/screens/live-summary.webp) | Grows | Suggested minutes | IAP-012 |

## Features

47 requirements.

### Translation

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| TRD-021 | Fix inconsistent translations | Should | [Compare translations](../../design/screens/compare-translations.webp) |
| TRD-022 | Review grammar automatically | Should | [Compare translations](../../design/screens/compare-translations.webp) |
| TRD-027 | Recognise idioms and adapt them to the target language | Should | [Translation editor](../../design/screens/translation-editor.webp) |

### Speakers

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| FAL-017 | Recognise the same speaker in different files of a project, only when turned on, with a voice signature kept locally | Could | [Speakers](../../design/screens/speakers.webp) |

### Geopolitics, politics and journalism

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| GEO-001 | Offer a glossary of countries, cities and regions | Should | [Glossaries](../../design/screens/glossaries.webp) |
| GEO-002 | Recognise the names of presidents, ministers and officials | Should | [Glossaries](../../design/screens/glossaries.webp), [People and context](../../design/screens/context.webp) |
| GEO-003 | Recognise international organisations | Should | [Glossaries](../../design/screens/glossaries.webp), [People and context](../../design/screens/context.webp) |
| GEO-004 | Recognise political parties | Should | [Glossaries](../../design/screens/glossaries.webp), [People and context](../../design/screens/context.webp) |
| GEO-005 | Recognise government institutions | Should | [Glossaries](../../design/screens/glossaries.webp), [People and context](../../design/screens/context.webp) |
| GEO-006 | Recognise military and diplomatic names | Should | [Glossaries](../../design/screens/glossaries.webp), [People and context](../../design/screens/context.webp) |
| GEO-007 | Keep foreign proper names | Must | [Glossaries](../../design/screens/glossaries.webp) |
| GEO-008 | Keep a custom dictionary of geopolitical terms | Must | [Glossaries](../../design/screens/glossaries.webp) |
| GEO-009 | Recognise acronyms and initials | Should | [Glossaries](../../design/screens/glossaries.webp), [People and context](../../design/screens/context.webp) |
| GEO-010 | Correct misheard names by their context | Should | [AI review](../../design/screens/ai-review.webp), [People and context](../../design/screens/context.webp) |
| GEO-011 | Recognise economic, military and diplomatic terms | Should | [Glossaries](../../design/screens/glossaries.webp), [People and context](../../design/screens/context.webp) |
| GEO-012 | Accept a specialised vocabulary for each project | Must | [Project settings](../../design/screens/project-settings.webp), [Glossaries](../../design/screens/glossaries.webp) |
| GEO-013 | Recognise quotes and statements | Should | [Analysis](../../design/screens/analysis.webp), [People and context](../../design/screens/context.webp) |
| GEO-014 | Mark questions and answers in interviews | Should | [Analysis](../../design/screens/analysis.webp), [People and context](../../design/screens/context.webp) |
| GEO-015 | Tell narration, commentary and direct speech apart | Could | [People and context](../../design/screens/context.webp) |
| GEO-016 | Use the contextual glossary to reduce errors in recognition and translation | Must | [Glossaries](../../design/screens/glossaries.webp), [People and context](../../design/screens/context.webp) |
| GEO-018 | Show every name correction as a traceable suggestion, with the original term visible | Must | [AI review](../../design/screens/ai-review.webp), [People and context](../../design/screens/context.webp) |
| GEO-019 | Record the date and the source of offices in the glossary, because officials change | Should | [Glossaries](../../design/screens/glossaries.webp) |
| GEO-020 | Set the preferred spelling of transliterated names, such as Zelensky or Zelenskyy | Should | [Glossaries](../../design/screens/glossaries.webp) |

### AI post-processing

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| IAP-001 | Correct grammar | Should | [AI review](../../design/screens/ai-review.webp) |
| IAP-002 | Improve punctuation | Should | [AI review](../../design/screens/ai-review.webp) |
| IAP-003 | Correct misrecognised words | Should | [AI review](../../design/screens/ai-review.webp) |
| IAP-004 | Recognise incomplete sentences | Should | [AI review](../../design/screens/ai-review.webp) |
| IAP-005 | Remove filler words, only when asked | Should | [AI review](../../design/screens/ai-review.webp) |
| IAP-006 | Remove repetitions, keeping the original | Should | [AI review](../../design/screens/ai-review.webp) |
| IAP-007 | Organise the text into paragraphs | Should | [AI review](../../design/screens/ai-review.webp) |
| IAP-008 | Write summaries | Should | [Analysis](../../design/screens/analysis.webp) |
| IAP-009 | Suggest titles | Should | [Analysis](../../design/screens/analysis.webp) |
| IAP-010 | Create chapters by subject | Should | [Analysis](../../design/screens/analysis.webp) |
| IAP-011 | Recognise the main topics | Should | [Analysis](../../design/screens/analysis.webp) |
| IAP-012 | Write meeting minutes | Could | [Analysis](../../design/screens/analysis.webp), [Live transcription: end](../../design/screens/live-summary.webp) |
| IAP-013 | Create notes and remarks | Could | [Analysis](../../design/screens/analysis.webp) |
| IAP-014 | Extract quotes | Should | [Analysis](../../design/screens/analysis.webp) |
| IAP-015 | Recognise questions and answers | Should | [Analysis](../../design/screens/analysis.webp) |
| IAP-016 | Keep a verbatim version and a reviewed version | Should | [Edit history](../../design/screens/edit-history.webp), [AI review](../../design/screens/ai-review.webp) |
| IAP-017 | Compare the text before and after the review | Must | [AI review](../../design/screens/ai-review.webp) |
| IAP-018 | Work in a separate layer, never overwriting the original transcript | Must | [AI review](../../design/screens/ai-review.webp) |
| IAP-019 | Let the user accept or reject each change the AI proposes | Must | [AI review](../../design/screens/ai-review.webp) |
| IAP-020 | Run post-processing with a local language model, besides APIs | Should | [Analysis](../../design/screens/analysis.webp), [AI review](../../design/screens/ai-review.webp) |
| IAP-021 | Link each summary, topic and quote to the audio it came from | Should | [Analysis](../../design/screens/analysis.webp) |

### What sets it apart

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| DIF-002 | Translate with cross review: one model translates, another reviews and a third rates the fidelity | Should | [Compare translations](../../design/screens/compare-translations.webp) |
| DIF-007 | Gather transcripts, interviews, documentaries and recordings in a searchable knowledge library | Should | [Library](../../design/screens/library.webp) |
| DIF-008 | Search by meaning, beyond the exact word | Should | [Library](../../design/screens/library.webp) |
<!-- plan:end -->

## Branches, in order

1. `docs/adr-local-language-model`
2. `feat/entity-recognition`
3. `feat/geopolitical-glossary`
4. `feat/offices-with-sources`
5. `feat/contextual-vocabulary`
6. `feat/review-layer`
7. `feat/ai-review-screen`
8. `feat/analysis`
9. `feat/analysis-screen`
10. `feat/context-screen`
11. `feat/cross-review`
12. `feat/consistency-check`
13. `feat/meaning-search`
14. `feat/library-screen`
15. `feat/voice-signature`
16. `test/fidelity`: statements that are false or offensive must come out unchanged
17. `test/hostile-text-analysis`
18. `docs/guides-analysis-glossaries`
19. `release/0.9.0`

## Windows, macOS and Linux

| System | What needs care |
|---|---|
| Windows | Same engine processes of phase 3 |
| macOS | Same engine processes of phase 3 |
| Linux | Same engine processes of phase 3 |

## Done when

- Errors in proper names fall on the reference set, and no statement changes its meaning.
- False, partisan or offensive statements come out exactly as said, in transcript, translation and review.
- Every sentence of a summary opens the audio it came from.
- Rejecting every suggestion leaves the transcript byte by byte as it was.

## Risks

| Risk | Answer |
|---|---|
| A model that corrects facts or softens speech | The fidelity test runs on every change of model or instruction, and a failure stops the release |
| Offices change | Each one has a date and a source, and asks to be checked again after ninety days |
