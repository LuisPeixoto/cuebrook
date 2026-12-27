# Command line

`cuebrook` does in a terminal what the app does with files. It uses the models and the plugins of the app, works on a library of its own that lasts as long as the command, and never touches your
projects.

## Install the command

*Settings, Automation, Install the cuebrook command*. It goes where a person can write without the password of the system:

| System | Place |
|---|---|
| macOS and Linux | `/usr/local/bin`, or `~/.local/bin` when the first one is closed |
| Windows | `%LOCALAPPDATA%\Microsoft\WindowsApps` |

If the terminal does not find it in `~/.local/bin`, add that folder to the `PATH`. Another program called `cuebrook` is never replaced. An AppImage cannot install the command, because its
files go away when it closes.

## Transcribe

```bash
cuebrook transcribe interview.mp4 --model large-v3-turbo-q5 --speakers auto --translate pt-BR,es --export srt,docx
```

| Option | What it does |
|---|---|
| `--model` | A model that is installed. Without it, the one that the app would suggest |
| `--language` | The language that is spoken, such as `pt`. Without it, it is found |
| `--speakers` | `auto`, or how many people there are |
| `--translate` | Languages, with commas |
| `--export` | `txt`, `srt`, `vtt`, `ass`, `ssa`, `sbv`, `csv`, `json`, `docx`, `pdf`, `xlsx`. Without it, `srt` |
| `--out` | A folder. Without it, beside each original |
| `--names` | Names to expect |
| `--json` | What happens, as lines of JSON for another program |

Files that exist are never replaced: the new one gets a number. When one file fails the others go on, and the command ends with an error.

## Other orders

```bash
cuebrook convert talk.srt talk.vtt        # subtitles, in any encoding
cuebrook models                           # what there is, and what is here
cuebrook models get whisper-base
cuebrook plugin new my-exporter --type export
```

[Plugins](plugins.md) says the rest of `cuebrook plugin`.

## Limits

- Outside services are not used from here, because nobody would see what is sent and what it costs.
- Dubbing, video and the review by a model are only in the app.
