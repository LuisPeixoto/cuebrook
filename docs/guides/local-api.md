# Local API

Other programs of your computer can ask Cuebrook to transcribe and can read what is ready. It is **off by default**.

## Turn it on

*Settings, Automation, Turn the local API on*. The app makes a password and keeps it in the keychain of the system. *Copy* gives it to you, and *Make a new password* makes the old one stop
working. The API answers while the app is open.

It only listens to `127.0.0.1`: nobody of the network can reach it. Requests that come from a page of the internet are refused, even with the right password.

## Requests

Every request has the password: `Authorization: Bearer <password>`.

| Request | What it gives |
|---|---|
| `GET /v1` | The name and the version |
| `GET /v1/projects` | The projects |
| `GET /v1/projects/{id}` | The files of one, and the languages that each one has |
| `GET /v1/projects/{id}/subtitles?lang=pt-BR` | The text. `format` can be `srt`, `vtt`, `ass`, `ssa`, `sbv`, `txt`, `csv` or `json`; `file` is only one file; `speakers=true` puts the names |
| `GET /v1/tasks`, `GET /v1/tasks/{id}` | What is being made |
| `POST /v1/transcriptions` | Starts one |

```bash
curl -s http://127.0.0.1:8734/v1/transcriptions \
  -H "Authorization: Bearer $CUEBROOK_PASSWORD" \
  -d '{ "file": "/Users/me/interview.mp4", "translate": ["pt-BR"], "speakers": true }'
```

It answers with `202` and the ids of the project, of the file and of each task. Only `file` is needed. `project`, `model`, `language`, `translate`, `speakers` and `names` are up to you. Without
a project, it goes to *Inbox*.

| Answer | Why |
|---|---|
| `400` | The request is not right |
| `401` | The password is missing or is another one |
| `403` | It did not come from a program of this computer |
| `404` | It does not exist |
| `409` | There is no text yet |

The reason is in `error`, such as `file-missing`.

## What it does not do

It does not erase, does not change the settings and does not send anything to an outside service.

## Watched folder

In the same page you choose a folder where every new file is transcribed while the app is open, with a preset for the sound, the speakers and the translation. What was already there is left
alone, a file is only taken when it stopped growing, and the originals stay where they are.
