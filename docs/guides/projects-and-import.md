# Projects and files

## Bringing files in

Drop files or folders anywhere in the window, or use *Import media*. The list says, for each file, what it is and whether it can come in:

| Answer | What it means | What to do |
|---|---|---|
| Ready | It has one audio track | Nothing |
| Choose the track | It has more than one | Click the answer and pick the one to transcribe. The others stay in the project |
| Picture only | It has no audio | It can come in, for subtitles made by hand |
| Damaged | It is empty, was cut, or is not media | Copy it again from the camera or the card |
| Protected | It has copy protection | Cuebrook does not remove it |

The nine audio formats are MP3, WAV, FLAC, AAC, M4A, OGG, OPUS, WMA and AIFF. The eight video ones are MP4, MKV, MOV, AVI, WebM, MPEG, M4V and TS.

After the files come in, Cuebrook prepares each one: a light copy of the sound, the waveform and a small picture. The app can be closed in the middle. It
goes on by itself the next time.

## What happens to the originals

Nothing. They stay where they are and are only opened to be read. A project keeps the address of each file and a signature of its content:

- **File not found**: it was moved, renamed or is on a disk that is not connected. *Find the file* accepts only the same file, whatever its new name.
- **File changed**: it has another size. The times of a text made from the old one may not fit.

## Organising

Projects go in folders, folders go in folders, and a project can have any number of tags. Drag a project to a folder, or use the three dots of its row.
Removing a folder never removes a project: what was inside moves up one level.

Projects in the bin stay for thirty days. *Remove for good* erases what Cuebrook made, never the original files.

## Where everything is

| System | Folder |
|---|---|
| Windows | `%APPDATA%\Cuebrook` |
| macOS | `~/Library/Application Support/Cuebrook` |
| Linux | `~/.local/share/Cuebrook` |

| Inside it | What it is |
|---|---|
| `library.db` | Every project, folder and tag |
| `projects/` | The light audio, the waveforms and the pictures. All of it can be made again from the originals |
| `backups/` | The five newest copies of the database, made before each update of its format |
| `logs/` | What the app did, in codes and numbers. It has no name of a file, a folder or a project |
| `settings.json` | The choices of *Settings* |

## Limits

| What | Limit |
|---|---|
| Files in one import | 5,000 |
| Name of a project or folder | 200 characters |
| Length of one file | 48 hours |
| Names on Linux | They must be valid Unicode |

There is no limit of projects or of size. A file of four hours takes the same memory as one of ten minutes: about 71 MB on macOS.
