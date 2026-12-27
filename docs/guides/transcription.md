# Transcription

## The first time

Cuebrook looks at the computer, suggests a model and downloads it. Then it transcribes eleven seconds of a speech, to show that it works here and how long an
hour of audio takes. No account and no key are asked for.

## Transcribing

Choose *New transcription*, or *Transcribe* in a project:

1. **Files.** Any number of them, from one project. A file that is still being prepared waits for its turn.
2. **Where.** On this computer, or in an outside service that you turned on.
3. **Language.** It is found by itself. Choosing it avoids mistakes in short or noisy recordings.
4. **Expected names.** Names of people, places and brands. They help the model to write them, and do not guarantee it.

The text appears as it is heard. A task can be paused, cancelled and tried again, and what is ready is saved as it comes. If the app is closed or the power goes
out, the task goes on from the last saved passage.

A passage with a mark deserves a second look: the model was unsure, or repeated itself. Cuebrook shows it and never corrects it.

*Export* writes TXT, SRT or VTT, and *Copy* puts the text on the clipboard.

## More than one language in a file

Mark *The file has more than one language* and choose which. Each passage is heard in its own language, and says which one it is. It takes a little longer, and a sentence that
changes language in the middle stays with one of them.

## Comparing

Transcribe a file again with another model, and *Compare transcripts* puts the results side by side. Where they disagree is where a mistake is most likely, above all in names and
numbers. Listen, choose, or accept the majority. Choosing changes the text in use, and can be undone.

## Who speaks

See [Speakers](speakers.md). For a noisy recording, see [Sound treatment](sound.md), and for speech that is happening now, [Live](live.md).

## Models

| Model | Download | Memory | For |
|---|---|---|---|
| Whisper tiny | 78 MB | 0.3 GB | Trying things |
| Whisper base | 148 MB | 0.4 GB | Old computers |
| Whisper small | 488 MB | 0.9 GB | Clear speech |
| Whisper medium | 1.5 GB | 2.1 GB | Better text, and slow |
| Whisper large-v3-turbo, compact | 574 MB | 1 GB | Every day. The suggestion for most computers |
| Whisper large-v3-turbo | 1.6 GB | 2.6 GB | The same, whole |
| Distil-Whisper large-v3.5 | 1.5 GB | 2.2 GB | Only English |
| Whisper large-v3 | 3.1 GB | 3.9 GB | The largest and the slowest. Not always the best text |

Each file comes from Hugging Face and is checked by size and SHA-256 when it arrives. A download that stops goes on from where it was. *Import file* accepts any
other model in the GGML format of whisper.cpp. *Models, Measure performance* runs the same sample with every installed model.

## Video card

A card that says it worked can still write nonsense, and we have seen one do it. So the first time a model is used, the card and the processor transcribe the same
sample. The card is used with that model only when its text is right and it is faster. If it stops in the middle, the processor goes on from the same point, and a
notice says so. *Settings, Performance* shows how the card did, and can turn it off.

| System | How |
|---|---|
| macOS with Apple silicon | Metal |
| macOS with Intel | The processor. The cards of these computers did not write the right text |
| Windows and Linux | Vulkan, with the driver of the card |

## Outside services

They are optional: OpenAI, Deepgram, AssemblyAI, Google, and any service that speaks as the transcription of OpenAI. In *Providers*, paste the key and test it. The
test sends no sound.

- **The key** goes to the keychain of the system: Keychain on macOS, Credential Manager on Windows, Secret Service on Linux. Without one, Cuebrook refuses to
  keep the key.
- **Before anything is sent**, a question says what goes, to whom and for how much.
- **The limit of the month** starts at ten dollars for each service. A task that would pass it stops before it sends. The numbers are estimates made with the
  published prices of 2026-12-25; the bill of the service is what counts. A compatible service has no known price, so it has no limit.
- **What is sent** is the sound of the parts that are not silent, the language and the expected names, with the ones of the glossaries of the project. Never the video, the name of the file or of the project.

OpenAI gives no times, so its subtitles come in pieces of up to 28 seconds.

## Offline

*Strict offline mode*, in *Models* and in *Privacy*, closes the only door the app has to the internet. Transcribing with an installed model works the same.

## Limits

- Two hours of speech took 14 minutes and 1.6 GB of memory with *Whisper base* on a computer of eight cores, with nothing missing. Larger models take longer.
- One transcription at a time, unless you choose more, up to four. Each one loads the model again.
- In silence and music, detecting speech first avoids most of the invented text, and not all of it.

## When something goes wrong

| What you see | What to do |
|---|---|
| Not enough memory | Choose a smaller model. What was ready is kept |
| The text has nothing to do with the recording | Choose the language by hand, and try a larger model |
| *Wrong text* beside the card | Nothing: the processor is used. After a new driver, *Try again* |
| The system has no keychain, on Linux | Install and unlock GNOME Keyring or KWallet |
