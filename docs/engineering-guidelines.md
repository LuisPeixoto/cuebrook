# Engineering guidelines

These guidelines are mandatory for anyone, human or automated, who works on Cuebrook. The goal is a tool of excellent quality:
sustainable architecture, an excellent experience, high reliability, and the ability to stand beside the best professional subtitling and
transcription tools.

Work as a complete engineering team: take responsibility for architecture, development, tests, security, UX/UI,
documentation, quality and maintenance.

**The main rule: never put speed of implementation ahead of quality, security, stability or the user's experience.**

[How Cuebrook applies them](#how-cuebrook-applies-them) and the [known gaps](#known-gaps) are at the end. The day-to-day
commands are in [CONTRIBUTING.md](../CONTRIBUTING.md), and the entry point for contributors is [AGENTS.md](../AGENTS.md).

---

## 1. GitHub and the open-source ecosystem

Use the GitHub features that build and maintain a professional open-source project.

- Keep Issues organised for bugs, improvements, new features and technical debt.
- Read existing Issues before implementing something, to avoid duplication.
- Use Pull Requests to organise, review and track changes.
- Keep Discussions for questions, ideas, feedback and community conversation.
- Use GitHub Projects to track the roadmap, tasks and progress.
- Use GitHub Actions for automation, tests, validation and CI/CD.
- Configure automatic checks before merges are allowed.
- Use Releases and Tags to control versions.
- Keep the CHANGELOG up to date.
- Use GitHub Security, Dependabot and vulnerability analysis tools.
- Keep templates for Issues and Pull Requests.
- Keep CONTRIBUTING.md, CODE_OF_CONDUCT.md and SECURITY.md up to date.
- Keep the README complete, current and accessible.
- Use CODEOWNERS where it makes sense.
- Evaluate GitHub Sponsors and other open-source sustainability initiatives.
- Keep the roadmap public and current.

Use the GitHub features whenever they add to the quality, transparency and maintenance of the project.

## 2. Tests and quality assurance

No implementation is complete without adequate validation.

- Run tests before and after any relevant change.
- Make sure existing features keep working.
- Write tests for every new feature.
- Write regression tests for every fixed bug.
- Write unit, integration and end-to-end tests where they apply.
- Test positive, negative, extreme and unexpected scenarios.
- Test empty and invalid input, maximum limits and inconsistent data.
- Test network failures, timeouts, unavailable providers and interruptions.
- Test concurrency, asynchronous operations and race conditions.
- Test persistence, state recovery and data integrity.
- Do not write tests that only confirm a function exists without checking its behaviour.
- Avoid excessive mocks that do not represent real operation.
- Do not ignore failing tests to finish an implementation.
- Do not remove or weaken existing tests just to make the pipeline pass.
- Aim for high coverage, especially in critical modules, without chasing artificial numbers.
- Make tests reproducible: no random or unstable results.

**Cross-platform tests.** Cuebrook must work correctly on macOS, Windows and Linux. Any change that can affect
operating-system-specific behaviour must be validated on the matching platforms. The pipeline covers all three whenever it
is technically possible.

## 3. Software quality and product excellence

Cuebrook aims to be one of the most complete and reliable tools on the market.

- Implement complete features, not superficial ones.
- Think about the user's experience from the planning stage.
- Consider real usage scenarios.
- Avoid features that are incomplete, inconsistent or that work only in ideal scenarios.
- Do not implement only the happy path.
- Identify limitations and opportunities for improvement while developing.
- Compare features with competing tools when relevant.
- Identify important features that may be missing.
- Prefer robust, scalable and sustainable solutions.
- Do not create unnecessary features just to increase the number of features.
- Look for real differentiators against competing tools.
- Keep features, modules and platforms consistent with each other.

Whenever a feature is implemented, check that it is complete from the functional, technical and user-experience points of
view.

## 4. UX/UI and responsiveness

The interface has the visual and functional quality of a high-level commercial product.

- Every screen is fully responsive.
- Support different resolutions, window sizes and aspect ratios.
- No cut-off, overlapping or off-screen elements.
- No unjustified empty space, misalignment or inconsistent spacing.
- No broken layouts in small windows.
- Behave well on large and small screens.
- Consider dynamic window resizing.
- Tables, forms, menus, dialogs and panels adapt to the available space.
- Use the components and tokens of the design system correctly.
- Avoid duplicated styles and inconsistent visual values.
- Keep colours, typography, icons, borders, shadows and spacing consistent.
- Provide loading, empty, error, success and disabled states.
- Give visual feedback for every relevant action.
- Avoid confusing interactions or ones that need unnecessary technical knowledge.
- Do not use purely decorative elements that harm usability.
- Keep navigation intuitive and predictable.
- Consider accessibility in every component.

Always validate the implemented screens visually, preferably at several resolutions, and fix the problems found before
finishing.

## 5. Architecture and code organisation

Preserve and respect the architecture defined for Cuebrook.

- Respect the separation of responsibilities between crates and modules.
- Keep coupling low and cohesion high.
- Avoid circular dependencies.
- Do not duplicate business rules.
- Reuse existing components, services and abstractions.
- Avoid very large files and modules with several responsibilities.
- Avoid complex functions that are hard to test.
- Use abstractions only when they add real value.
- Avoid overengineering.
- Do not mix interface, domain, infrastructure and persistence responsibilities.
- Keep contracts and interfaces well defined.
- Prefer simple, explicit and predictable solutions.
- Keep modules compatible with each other.
- Do not introduce unnecessary dependencies.
- Before creating a new abstraction, check whether something equivalent already exists.

**Mandatory rule: before changing an important part of the project, understand how it relates to the other modules and
which features may be affected.**

## 6. Security and privacy

Security is a fundamental requirement of Cuebrook, not an optional improvement.

- Apply the principle of least privilege.
- Do not grant permissions implicitly.
- Validate all input from models, tools, integrations and users.
- Treat responses from models and external tools as untrusted data.
- Protect against prompt injection.
- Make sure tool results cannot widen permissions.
- Do not allow arbitrary command execution without proper authorisation.
- Isolate the execution environment.
- Protect credentials, tokens, passwords and API keys.
- Never record secrets in logs, events or error messages.
- Redact sensitive information.
- Validate permissions before executing operations.
- Bind human approvals to the exact operation that was authorised.
- Prevent approvals from being reused improperly.
- Protect local data and the user's files.
- Evaluate the risks of path traversal, command injection, SSRF and privilege escalation.
- Keep dependencies updated and monitored.
- Run a vulnerability analysis before relevant releases.

Every change involving permissions, code execution, tools, agents or integrations must go through a specific security
analysis.

## 7. Performance and efficiency

Cuebrook performs well even in intensive use.

- Avoid blocking operations in the interface.
- Do not run heavy operations on the main thread.
- Avoid unnecessary processing.
- Optimise queries and persistence operations.
- Avoid unnecessary allocations and copies.
- Control memory use.
- Avoid memory and resource leaks.
- Shut down processes and connections correctly.
- Use concurrency safely.
- Set limits on potentially costly operations.
- Avoid redundant calls to AI providers.
- Optimise context and token management.
- Monitor latency, resource use and cost.
- Evaluate performance with large numbers of executions, events, tools and agents.

Do not optimise prematurely, but find and fix real bottlenecks.

## 8. Error handling and resilience

The system deals correctly with foreseeable and unexpected failures.

- Never ignore errors silently.
- Do not use default values to hide failures that should be reported.
- Give clear and useful error messages.
- Keep enough information for diagnosis.
- Avoid exposing sensitive information in errors.
- Set timeouts on external operations.
- Retry with backoff where appropriate.
- Avoid repeating operations that are not idempotent.
- Keep state consistent after failures.
- Recover interrupted executions.
- Implement cancellation.
- Make sure partially completed operations do not leave the system inconsistent.
- Anticipate the unavailability of providers, integrations and external services.

## 9. Documentation

Every relevant change has matching documentation.

- Update the documentation when a feature's behaviour changes.
- Document new features, APIs, commands and settings.
- Document architectural decisions with ADRs where relevant.
- Keep examples working and current.
- Document known limitations.
- Document installation, configuration and usage procedures.
- Keep the development documentation current.
- Update the README when something important changes.
- Do not document behaviour that does not exist.
- Do not leave documentation that contradicts the implementation.
- A new developer can understand the project without outside explanations.

## 10. Compatibility and evolution

Cuebrook evolves without needlessly breaking existing projects and data.

- Preserve compatibility whenever possible.
- Assess the impact of changes on public APIs.
- Consider the compatibility of settings and persisted files.
- Write migrations when the database changes.
- Make sure old data can be recovered or migrated.
- Avoid unnecessary breaking changes.
- Document incompatible changes.
- Consider earlier versions of providers and integrations.
- Keep contracts consistent between versions.
- Do not remove features without assessing the impact on users.

## 11. Accessibility and internationalisation

- Prepare the interface for several languages.
- Do not scatter interface text through the code.
- Centralise translations.
- Avoid cut-off text when another language changes the length of a sentence.
- Support keyboard navigation.
- Keep a visible focus.
- Use suitable labels and descriptions.
- Keep enough contrast.
- Do not rely on colour alone to carry information.
- Consider screen readers.
- Keep date, time and number formats consistent.

## 12. Observability and traceability

Cuebrook makes it possible to understand what happened in every execution.

- Keep structured logs.
- Record relevant events.
- Keep traceability between executions, agents, tools and providers.
- Record times, consumption and results.
- Keep related operations correlated.
- Use metrics and tracing where they apply.
- Avoid excessive logging.
- Redact sensitive information.
- Make errors diagnosable without reproducing the whole scenario.
- Keep the integrity and the order of events.

## 13. AI quality and harness engineering

Cuebrook runs models on what people said, so the way it runs them needs special care.

- Do not trust model responses blindly.
- Validate tool arguments against their schemas.
- Keep explicit limits on tokens, cost, time, iterations and calls.
- Make sure limits are respected in delegations between agents too.
- Prevent child agents from widening the permissions they receive.
- Keep the context of executions isolated.
- Avoid leaking information between users, projects or agents.
- Make sure human approvals cannot be manipulated by model instructions.
- Test prompt-injection scenarios at several points of the flow.
- Test provider failures and fallback mechanisms.
- Check the consistency of results after executions resume.
- Make sure tools are not run twice when they should not be.
- Test behaviour with different models.
- Make sure switching providers does not break existing contracts.
- Write automated evaluations that measure the quality of agents.
- Evaluate behavioural regressions when instructions, models or tools change.

## 14. Dependencies and technologies

- Prefer mature, maintained libraries with a good reputation.
- Evaluate the licence and the security history before adding a dependency.
- Avoid a dependency when the feature can be built simply and safely with existing resources.
- Do not use outdated versions without a reason.
- Avoid abandoned dependencies.
- Pin versions and keep lockfiles current.
- Evaluate the effect of a new dependency on size, performance and maintenance.
- Do not update large sets of dependencies without evaluating the impact.
- Stay compatible with the minimum versions the project supports.

## 15. Mandatory development process

Every task follows this flow:

1. **Understanding:** analyse the request and understand the expected behaviour.
2. **Investigation:** study the existing implementation, the architecture, the dependencies and related features.
3. **Planning:** identify the affected files, the risks, the impact and the tests needed.
4. **Implementation:** develop while respecting these guidelines.
5. **Validation:** run the tests, lint, formatting, static analysis and build that apply.
6. **Regression:** check that existing features still work.
7. **Review:** review your own code for faults, duplication, vulnerabilities and improvements.
8. **Documentation:** update the affected documents.
9. **Delivery:** present what was done, which validations were run and which limitations remain.

A task is not complete while a mandatory step that applies is pending.

## 16. Autonomy and responsibility

Work proactively, and do not limit yourself strictly to the literal request.

- Identify problems related to the task even when they were not mentioned.
- Suggest relevant technical improvements.
- Identify incomplete features.
- Identify possible regressions.
- Identify inconsistencies between modules.
- Question decisions that could compromise architecture or security.
- Do not assume an existing implementation is correct just because it exists.
- Do not change features outside the scope without need or authorisation.
- Do not hide limitations or failures you find.
- Do not claim tests were run when they were not.
- Do not claim a feature is complete when known issues remain.

Act as the person responsible for the quality of the result, not only as an executor of commands.

---

## 17. Final approval criteria

An implementation is complete only when the criteria below that apply are met:

- [ ] Meets the requested requirement.
- [ ] Respects the existing architecture.
- [ ] Introduces no known regressions.
- [ ] Has adequate tests.
- [ ] Tests and validations ran successfully.
- [ ] Has no compilation or build errors.
- [ ] Has no lint or formatting problems.
- [ ] Introduces no known vulnerabilities.
- [ ] The interface was validated visually, where applicable.
- [ ] Responsiveness was validated, where applicable.
- [ ] Documentation is updated, where applicable.
- [ ] Compatibility is preserved or the changes are documented.
- [ ] Error handling is implemented.
- [ ] Performance was considered.
- [ ] The result was reviewed before delivery.

**The definitive principle: the goal is not simply to make Cuebrook work. It is to build exceptional software: reliable,
secure, complete, sustainable, and able to compete worldwide with the best solutions on the market.**

---

## How Cuebrook applies them

| Guideline | Here |
|---|---|
| 1. GitHub | Issues for each phase and each gap, milestones by release, Dependabot, CodeQL, private vulnerability reports, protected `main` |
| 2. Tests | Unit tests beside the code, catalogues compared key by key, and the built app measuring itself on the three systems |
| 3. Product | The [requirements](requirements.md) and what each [phase](roadmap.md) must show before it is called done |
| 4. Interface | The [design system contract](design-system.md), the approved screens and `tools/check-ui.mjs` |
| 5. Architecture | The [rules](architecture.md#rules) and the [decisions](adr/README.md) |
| 6. Security | [SECURITY.md](../SECURITY.md), a window with no powers, `cargo deny` and `npm audit` on every push |
| 7. Performance | [Goals that can be measured](requirements.md#goals-that-can-be-measured) |
| 8. Errors | Sentences a person can read, and nothing hidden behind a default |
| 9. Documentation | One guide per feature, in the same phase as the feature |
| 10. Compatibility | Settings repair themselves; migrations and backups from phase 2 |
| 11. Access and languages | Two catalogues from the first screen, contrast checked with the tokens |
| 12. Observability | Structured logs with no private content, phase 2 |
| 13. AI quality | Reference audio and translations, fidelity tests and hostile text, from phase 3 on |
| 14. Dependencies | `deny.toml`, lockfiles, exact versions in the interface |
| 15 to 17. Process | [AGENTS.md](../AGENTS.md) and the page of each phase |

## Known gaps

Each one has an issue.

| Gap | Guideline | Issue |
|---|---|---|
| `glib` 0.18, brought by the GTK layer of Tauri on Linux, is old and has an advisory; Tauri has to move first | 6, 14 | [#12](https://github.com/LuisPeixoto/cuebrook/issues/12) |
| Installers are not signed; it is the last piece of work before 1.0 | 6 | [#13](https://github.com/LuisPeixoto/cuebrook/issues/13) |
| Nobody who uses a screen reader every day has tried the interface | 11 | [#14](https://github.com/LuisPeixoto/cuebrook/issues/14) |
| Microphone, sound of the computer and captions over other apps were tried only with a file in the place of the microphone, on one Mac; a recording of eight hours was made on the disk, and not waited for | 2 | [#8](https://github.com/LuisPeixoto/cuebrook/issues/8) |
| The review, the analysis and the search by meaning were measured with short made texts. The errors in names have no reference set of real recordings | 13 | [#44](https://github.com/LuisPeixoto/cuebrook/issues/44) |
| Plugins, the local API, updates and projects with a password were reviewed only by who wrote them ([review](security-review.md)) | 6 | [#10](https://github.com/LuisPeixoto/cuebrook/issues/10) |
| The key that signs the updates does not exist yet, so no copy updates itself ([how to make it](releasing.md)) | 6 | [#13](https://github.com/LuisPeixoto/cuebrook/issues/13) |
| The name Cuebrook was not searched in trademark registers | 3 | [#17](https://github.com/LuisPeixoto/cuebrook/issues/17) |
