# 0006. Each engine is a program of its own, and proves itself before it is used

**Status:** accepted, phase 3.

## Situation

A model can ask for more memory than there is, and a driver can take the whole process down. whisper.cpp has one build for each kind of acceleration, and the
core of this project has no `unsafe` code.

There is worse than a crash. On an Intel Mac with an AMD Radeon RX 6600 XT, whisper.cpp 1.9.6 with Metal **ended with success and wrong text**:

| Model and audio | CPU, 8 threads | Metal |
|---|---|---|
| base, 66 s of English | 2.4 s, right | 28.5 s, `can, ( ( ( ( (` |
| large-v3-turbo q5, 7 s of Portuguese | 9.1 s, right | 13.4 s, `, a.` |

## Decision

- **`cuebrook-worker`** is a small program over the C interface of whisper.cpp, built by `tools/build-worker.sh` from a source pinned by version and SHA-256, one
  build for each acceleration. It reads one request and writes one JSON object by line: ready, progress, passage, end or problem.
- **One process for one task.** The app reads the lines, saves each passage in the database as it arrives, and ends the process to pause or to cancel. Going on
  means a new process that starts after the last passage saved.
- **An acceleration is only offered after it transcribes a known sample correctly** on that computer. The answer is kept for that worker, that model and that
  device, and asked again when one of them changes. Success as an exit code proves nothing.
- **The CPU build is always there** and is what every doubt falls back to. On Macs with Intel it is the only one.
- Whatever the engine, the app sees the same contract: what it can do, and the same passages, words, times and confidence.

## Cost

Loading the model again at each task and at each pause: some seconds with the large ones. A sample to transcribe before the first use of a GPU.
