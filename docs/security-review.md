# Security review of version 1.0

What was added in phase 10 opens doors that did not exist: code of other people, requests of other programs, an app that replaces itself, and passwords. This page says who could attack each one, what stops them, how it was
tried and what is left. It was made by who wrote the code, on 2026-12-27. **Nobody from outside has reviewed it yet.**

## Plugins

| Someone could… | What stops it | Tried by |
|---|---|---|
| Read files, or run programs | WebAssembly in an interpreter, with no folder, no socket and no process. What is not in a short list of functions stops the plugin at the start | `cage.rs`: asks for files, for folders, and for functions that do not exist |
| Break or hold the app | A process of its own, limits of memory and of time, and it is turned off after three failures | `tests/plugins.rs`: breaks, never ends, talks without end, a line without an end |
| Send a text to another address | It has no network. The app asks for it, only by HTTPS, only to the names in the manifest, that the person saw. Names of the home network and numbers are refused, and a redirection is not followed | Ten addresses that look like the right one |
| Take a key | The app puts it in the header. The plugin only knows where it goes | The same tests |
| Ask for more in an update | What is new starts forbidden, and another author is refused | `folder.rs` |
| Hide something in the package | Only the files that are expected, with limits, and the signature covers each of them | `package.rs` |

**What is left.** A plugin that a person allowed to use the internet can send what it is given to the addresses that it declared. The app asks before each sending, and says where. A service that repeats a key in its answer would show it to the plugin.

## Local API

| Someone could… | What stops it | Tried by |
|---|---|---|
| Ask from another computer | It listens only to `127.0.0.1`, and there is no choice for another one | The built app |
| Ask from a page of the internet | `Origin` and `Sec-Fetch-Site` are refused, and so is another name for this computer, that is how a page gets around the first two | 18 wrong requests, and the built app |
| Guess the password | 256 bits, compared in constant time, and a third of a second for each mistake | The same |
| Hold it | 16 at once, ten seconds for each, and limits for every size | The same |
| Send a recording to a service through it | It never uses a service, nor a plugin | `another_program_reads…` |

On Linux there is another server, only for the films that the window plays ([why](adr/0018-films-on-linux.md)):

| Someone could… | What stops it | Tried by |
|---|---|---|
| Ask for a film from another program, or from a page of the internet | It listens only to `127.0.0.1`, and the address has 256 bits made at each opening. Another name for this computer is refused | `nobody_else_gets_anything` |
| Read another file of the computer | It takes the number of a film of the library, and never a path | The same |
| Hold it | 16 at once, and who leaves is forgotten | `one_that_is_paused…` |

**What is left.** Any program of the same person can read the keychain or the library. That is so with or without the API.

## Updates

| Someone could… | What stops it | Tried by |
|---|---|---|
| Publish something else | An Ed25519 signature over the list, and the checksum of each file | Another publisher, a file that changed on the way, and one that changed on the disk |
| Hide a correction | A list older than the known one is refused | An old list with a good signature |
| Leave the app broken | The new one is checked beside the old one, that comes back when something fails | An app with a bad signature, and the built app |

**What is left.** Who takes the key of the signature can publish to everyone. It is not in the repository, and [a page](releasing.md) says how to keep it. Without certificates of Apple and of Windows, the first installation is only protected by HTTPS and by `SHA256SUMS`.

## Projects with a password

| Someone could… | What stops it | Tried by |
|---|---|---|
| Read a closed project | X25519 and ChaCha20-Poly1305, in the format of age. A password goes through scrypt with 256 MB | Files in both directions with the library of the author of the format |
| Find what was left behind | What leaves the database is written over with zeros, its journal is emptied, and the folders leave | A search for a sentence in every file, in the tests and in the built app |
| Change a closed file | Every piece is authenticated, and a cut one is noticed | One bit in 220 places of the header and along the file, and seven cuts |
| Ask for all the memory with a file | The effort that a file asks for has a limit | Seven wrong ones |

**What is left.** An open project is not protected. A drive of flash memory can keep old pages. The code that puts the cryptography together is ours, some 400 lines, and is the first thing that someone from outside should read.

## The rest

- `cargo deny` and `npm audit` run in every push. The exceptions have a reason in `deny.toml`.
- No `unsafe` in the code of this repository, in Rust.
- The window got no new power: it says which page to open by a name, and never an address or a path.
- The folder that is watched is only read, and its sound does not go through plugins or services.
- Uninstalling erases only what the app made, by a list of names. What it does not know stays.
