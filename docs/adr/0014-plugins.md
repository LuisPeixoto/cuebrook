# 0014. A plugin is a WebAssembly program that only reads and writes lines

- **Date**: 2026-12-27
- **Phase**: 10
- **Status**: accepted

## Context

People need to add exporters, translators, services and more, without waiting for this project. Code of someone else is the easiest way into a computer full of private recordings. A
plugin that fails cannot take the app with it.

## Decision

- **A plugin is a file `.cueplugin`**: a ZIP with `plugin.json`, `plugin.wasm` and, for the ones that bring models, the files of the models. Nothing else is read from it.
- **The code is WebAssembly for WASI preview 1**, that Rust, C, Go and many others make. It gets the input, the output, a clock and random numbers. **It gets no file, no network, no
  argument, no variable and no other program**: those functions are not there to be called.
- **It talks in lines of JSON.** The app says what it wants, and the plugin answers. A plugin that needs the internet writes what it wants to ask, and the app asks for it, by the same
  door of everything else, only to the addresses that are in its manifest and that a person allowed. A key is put in by the app, and the plugin never sees it.
- **It runs in a process of its own**, over `wasmi`, that is an interpreter written in Rust. It has a limit of memory and of time, and the process ends with the task.
- **Permissions start off.** The texts, the sound, the folder where files go and the internet are allowed one by one. A plugin without what it needs does not run, and says which one is missing.
- **Three failures in a row turn a plugin off.**
- **A signature says that the file is whole and of the same author as before.** It uses Ed25519. It does not say that the author is good: nobody checks that. An update with another key is
  refused.
- **A version of the protocol and the oldest app that works** are in the manifest. What does not match is installed off, and cannot be turned on.

## Not chosen

- **Wasmtime.** It is much faster, by writing machine code while it runs. On macOS that needs an exception in the signature of the app, that all of the app would have. It also brings ten times
  more code to keep up to date.
- **JavaScript or Python inside the app.** Closing every door of a language made with all of them open does not end.
- **Native libraries.** They can do everything that the person can.

## Consequences

- An interpreter is ten to fifty times slower than the processor. Plugins of audio work, and a model of speech inside a plugin does not: a plugin brings the file of the model, and Whisper or
  llama.cpp, that are in the app, run it.
- A plugin cannot draw in the window. What it offers appears in the places that the app has for its kind.
