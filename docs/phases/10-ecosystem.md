# Phase 10: Ecosystem (v1.0.0)

**Goal.** Anyone installs it, extends it and automates it. Version 1.0.

**Depends on.** Phase 9.

## What ships

- **Plugins** of eight kinds, isolated, with permissions, versions and a kit to build them.
- **Command line** and **local API**, off by default and with authentication.
- **Signed installers** in every format, notarised on macOS, and a full installation with models.
- **Automatic updates**, signed, for the app and for its components.
- **Encrypted projects.**
- **macOS with Intel** as a supported system, or a written reason why not.
- **Uninstall** that lets the user choose what stays.

<!-- plan:start -->
## Screens

3 new, 7 that grow. Each one follows its picture in `design/screens/`.

| Screen |  | Delivers in this phase | Requirements |
|---|---|---|---|
| [Project settings](../../design/screens/project-settings.webp) | Grows | Encryption of the project | SEG-005 |
| [Backup and sharing](../../design/screens/backup.webp) | Grows | Encrypted project files | SEG-005 |
| [First run](../../design/screens/first-run.webp) | Grows | The full installation, with models already on disk | DIS-012 |
| [Plugins](../../design/screens/plugins.webp) | New | Installation, permissions, compatibility and isolation | PLG-001, PLG-002, PLG-003, PLG-004, PLG-005, PLG-006, PLG-007, PLG-008, PLG-009, PLG-010, PLG-011, PLG-012, PLG-013 |
| [Automation](../../design/screens/automation.webp) | New | Command line, local API and the plugin kit | EXP-020, EXP-021, EXP-023, PLG-009 |
| [Settings: privacy and storage](../../design/screens/settings-privacy.webp) | Grows | Encryption | SEG-005 |
| [Settings: updates](../../design/screens/settings-updates.webp) | Grows | Signed updates of the app and of its components | PLT-013, DIS-008, DIS-009, DIS-014 |
| [About and licences](../../design/screens/settings-about.webp) | Grows | Every licence notice that ships | DIS-015 |
| [Install](../../design/screens/install.webp) | Grows | Signed installers in every format and the full installation | PLT-005, DIS-001, DIS-002, DIS-003, DIS-004, DIS-005, DIS-006, DIS-007, DIS-009, DIS-010, DIS-012, DIS-014 |
| [Uninstall](../../design/screens/uninstall.webp) | New | Choice of what stays on the computer | DIS-013 |

## Features

34 requirements.

### Platform and architecture

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| PLT-005 | Run on macOS with Intel, where technically possible | Should | [Install](../../design/screens/install.webp) |
| PLT-013 | Update the app and its components independently | Should | [Settings: updates](../../design/screens/settings-updates.webp) |

### Export and integration

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| EXP-020 | Work with other tools through the command line (CLI) | Should | [Automation](../../design/screens/automation.webp) |
| EXP-021 | Offer a local API for future automation | Could | [Automation](../../design/screens/automation.webp) |
| EXP-023 | Keep the local API off by default, limited to this computer and with authentication | Must | [Automation](../../design/screens/automation.webp) |

### Security and privacy

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| SEG-005 | Offer optional encryption of projects | Could | [Project settings](../../design/screens/project-settings.webp), [Backup and sharing](../../design/screens/backup.webp), [Settings: privacy and storage](../../design/screens/settings-privacy.webp) |

### Quality

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| QUA-014 | Test installation and updates | Must | n/a |

### Plugins

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| PLG-001 | Accept transcription plugins | Should | [Plugins](../../design/screens/plugins.webp) |
| PLG-002 | Accept translation plugins | Should | [Plugins](../../design/screens/plugins.webp) |
| PLG-003 | Accept diarization plugins | Could | [Plugins](../../design/screens/plugins.webp) |
| PLG-004 | Accept audio processing plugins | Could | [Plugins](../../design/screens/plugins.webp) |
| PLG-005 | Accept export plugins | Should | [Plugins](../../design/screens/plugins.webp) |
| PLG-006 | Accept AI plugins | Could | [Plugins](../../design/screens/plugins.webp) |
| PLG-007 | Accept provider plugins | Should | [Plugins](../../design/screens/plugins.webp) |
| PLG-008 | Accept plugins with custom models | Could | [Plugins](../../design/screens/plugins.webp) |
| PLG-009 | Offer an SDK to build extensions | Should | [Plugins](../../design/screens/plugins.webp), [Automation](../../design/screens/automation.webp) |
| PLG-010 | Control the versions and the compatibility of plugins | Must | [Plugins](../../design/screens/plugins.webp) |
| PLG-011 | Give each plugin its own permissions | Must | [Plugins](../../design/screens/plugins.webp) |
| PLG-012 | Turn plugins on and off independently | Must | [Plugins](../../design/screens/plugins.webp) |
| PLG-013 | Isolate plugins, so one that fails does not bring the app down | Must | [Plugins](../../design/screens/plugins.webp) |

### Distribution

| ID | Requirement | Priority | Screens |
|---|---|---|---|
| DIS-001 | Offer an .exe installer for Windows | Must | [Install](../../design/screens/install.webp) |
| DIS-002 | Offer an .msi installer for Windows | Should | [Install](../../design/screens/install.webp) |
| DIS-003 | Offer a .dmg for macOS | Must | [Install](../../design/screens/install.webp) |
| DIS-004 | Offer an .app for macOS | Must | [Install](../../design/screens/install.webp) |
| DIS-005 | Offer a .deb for Linux | Must | [Install](../../design/screens/install.webp) |
| DIS-006 | Offer an .rpm for Linux | Should | [Install](../../design/screens/install.webp) |
| DIS-007 | Offer an AppImage for Linux | Must | [Install](../../design/screens/install.webp) |
| DIS-008 | Update automatically | Must | [Settings: updates](../../design/screens/settings-updates.webp) |
| DIS-009 | Sign the installers, where possible | Must | [Settings: updates](../../design/screens/settings-updates.webp), [Install](../../design/screens/install.webp) |
| DIS-010 | Install without external dependencies | Must | [Install](../../design/screens/install.webp) |
| DIS-012 | Offer a full installation with models already chosen | Could | [First run](../../design/screens/first-run.webp), [Install](../../design/screens/install.webp) |
| DIS-013 | Uninstall with control over the models and projects kept | Should | [Uninstall](../../design/screens/uninstall.webp) |
| DIS-014 | Notarise the app on macOS, so it opens without being blocked | Must | [Settings: updates](../../design/screens/settings-updates.webp), [Install](../../design/screens/install.webp) |
| DIS-015 | Include the licence notices of every component and model that ships | Must | [About and licences](../../design/screens/settings-about.webp) |
<!-- plan:end -->

## Branches, in order

1. `docs/adr-plugins`
2. `feat/plugin-host`
3. `feat/plugin-permissions`
4. `feat/plugin-kit`
5. `feat/plugins-screen`
6. `feat/command-line`
7. `feat/local-api`
8. `feat/automation-screen`
9. `feat/encrypted-projects`
10. `ci/signing`
11. `ci/notarisation`
12. `feat/updater`
13. `feat/component-updates`
14. `feat/full-installation`
15. `feat/uninstall`
16. `feat/licence-notices`
17. `test/clean-machines`: install, update and remove
18. `test/hostile-plugins`
19. `docs/site`
20. `docs/security-review`
21. `release/1.0.0`

## Windows, macOS and Linux

| System | What needs care |
|---|---|
| Windows | `.exe` and `.msi`, code signing, SmartScreen |
| macOS | `.dmg` and `.app`, Developer ID, notarisation, both processors |
| Linux | `.deb`, `.rpm` and AppImage; updates only for the AppImage, the others through the packages |

## Done when

- Install, update and remove work on a clean computer of each system, and nothing is left that the user did not choose to keep.
- A plugin that crashes, hangs or asks for more than it was given does not affect the app or the projects.
- The local API refuses every request without the password and every one from another computer.
- A security review of plugins, API, updater and encryption is written, and nothing serious stays open.

## Risks

| Risk | Answer |
|---|---|
| Certificates cost money and take time | Signing is the last piece of work before 1.0; without certificates, 1.0 says plainly that it is not signed |
| Plugins as a way in | No permission by default, isolation by process, and hostile plugins in the tests |
