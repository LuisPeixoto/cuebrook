# Fixtures

One file of two seconds for each format of the requirements, made with a test tone and a test picture, plus the ones that go wrong:

| File | What is wrong with it |
|---|---|
| `cut-end.mp4` | Has 60% of its bytes: a copy that stopped |
| `cut-index.mov` | Lost its index: a camera that ran out of battery |
| `letter.mp4` | Is a text with the wrong extension |
| `no-sound.mp4` | Has no audio track |
| `protected.m4a` | Is encrypted (common encryption, with a key made for the test) |
| `two-tracks.mkv` | Nothing: it has two audio tracks, with names and languages |

Nothing in them was recorded or belongs to anyone.
