# Plugins

A plugin adds a format, an engine, a language or a model. It runs in a box: it does not see your files, your projects, your keys or the internet, and only gets what you give to it.

![The page of plugins, with what one of them asks for](../images/plugins-dark.webp)

## Use one

1. *Plugins, Install from a file*, and choose a `.cueplugin`. Or *Discover*, and *Get the list*: it is kept in this repository, and your computer only asks for it when you press the button.
2. Turn it on. The app says what it asks for, in words, and you decide.
3. It appears where it works:

| Kind | Where |
|---|---|
| Export | In *Export*, below the formats of the app |
| Transcription, model | In the engines of *New transcription* |
| Translation | In the engines of *New translation* |
| Speakers | In *Speakers*, beside the button that finds the voices |
| Audio | In the tools of *Audio* |
| AI | In the review, the analysis and the context |

A plugin that uses the internet says to which addresses, and the app asks before each sending. If it needs a key, you give the key to the app, that keeps it in the keychain. **The plugin never sees it.**

A plugin that breaks, hangs or answers something else does not affect the app. After three failures in a row it is turned off, and the page says why. An update from another author is refused,
and whatever is new in what it asks for starts forbidden.

## Make one

You need [Rust](https://rustup.rs) and `rustup target add wasm32-wasip1`. Any language that compiles to WebAssembly with WASI also works.

```bash
cuebrook plugin new my-exporter --type export
cd my-exporter
cargo build --release --target wasm32-wasip1
cp target/wasm32-wasip1/release/my-exporter.wasm plugin.wasm
cuebrook plugin check .
cuebrook plugin pack .
```

`--type` is `transcription`, `translation`, `speakers`, `audio`, `export` or `ai`. `check` runs it in the same box of the app, with an example. The three plugins in
[`plugins/`](../../plugins/README.md) are complete.

### `plugin.json`

```json
{
  "id": "com.example.my-exporter",
  "name": "My exporter",
  "version": "1.0.0",
  "cuebrook": "1.0.0",
  "protocol": 1,
  "kinds": ["export"],
  "needs": ["texts", "output"],
  "formats": [{ "id": "xml", "name": "My format", "extension": "xml" }]
}
```

| Field | What it is |
|---|---|
| `id` | Never changes, and is the name that the app knows |
| `cuebrook` | The oldest version that it works with |
| `needs` | `texts`, `sound`, `output`, `internet`. Nothing else exists |
| `hosts` | The only addresses that it can ask for, always with HTTPS |
| `key` | How the service calls its key, if there is one |
| `models` | Files inside the package: `.bin` for Whisper, `.gguf` for the ones of language |

### The conversation

The app writes one line of JSON, and the plugin answers in lines of JSON. `src/kit.rs` does it for you.

| The plugin says | And then |
|---|---|
| `{"more": {}}` | It gets the next piece of the sound, or `{"end": true}` |
| `{"part": …}` | It gives a piece of the answer |
| `{"fetch": {"method", "url", "headers", "body"}}` | The app asks for it and gives back `status` and `body`. `{key}` in a header becomes the key |
| `{"log": "…"}` | A line for who is making the plugin |
| `{"done": …}` | The answer. The plugin ends |
| `{"error": "…"}` | It could not. The person reads why |

| `do` | It gets | It answers |
|---|---|---|
| `export` | `format`, `project`, `name`, `language`, `rate`, `length`, `lines` with `from`, `to`, `speaker`, `text`, `beside` | `files`, each with `name` and `text`, or `bytes` in base64 |
| `translate` | `from`, `to`, `lines`, `terms` | `lines`, the same number, `null` for the ones that it does not know |
| `answer` | `text`, `most` | `text` |
| `transcribe` | `language`, `expect`, `length`, and pieces of sound | Parts with `from`, `to`, `text`, and `words` if it knows them |
| `speakers` | `people`, `length`, and pieces of sound | `turns` with `from`, `to`, `speaker`, a number |
| `audio` | `rate`, `channels`, `length`, and pieces of sound | Parts with `audio`, of the same length |

Times are milliseconds. Sound is in base64: 16 bits at 16 kHz to transcribe and to find speakers, and 32-bit floats, one for each channel in turn, for `audio`.

### Sign it

```bash
cuebrook plugin key my.key                # once. Keep it secret, and keep a copy
cuebrook plugin pack . --key my.key
```

With a signature, only you can publish an update. Without one, the app says that the plugin is not signed.

### Put it in the list

Open a pull request that adds it to [`plugins/index.json`](../../plugins/index.json), with the address of the file, its `size` and its `sha256`. The code has to be public.

## Limits

- 512 MB of memory, and three minutes without an answer.
- It runs in an interpreter, much slower than a program of the system. It is good for text and for filters, and not for a model: bring the model in `models`, and the engines of the
  app run it.
- It has no window and no files of its own.
