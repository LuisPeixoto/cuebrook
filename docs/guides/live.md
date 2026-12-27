# Recording and live transcription

## Recording

*Record* keeps a narration or a conversation in a project. Choose the device, look at the level, and start. *Mark this moment* leaves a mark that becomes a note in the text.
There is an automatic pause in the silence, a warning when the sound distorts, and the transcription can start by itself at the end.

## Live

*Live* writes what is said while it is said.

1. **Where the sound comes from:** the microphone, the sound of the computer (a call, a video), and a second input. Each one has a track of its own in the file.
2. **Languages:** the spoken one is found by itself. With a translation model, each sentence is translated when it ends.
3. **Speed:** a quick answer changes the text each second, and a calmer one uses less of the processor. A small model keeps up better.
4. **Before you record:** you say that everyone knows. In many places the law asks for it.

The text that can still change is lighter. When you go to another page, a mark at the top says that a recording is happening, and takes you back.

At the end, the recording is in the project with its text, its people, its translation and its marks. It can be transcribed again with a more accurate model, and the live version
stays beside it.

## Captions over other apps

*Open the caption window* shows the last sentence over anything else, in one language or two, with three sizes. Drag it, or move it with the arrow keys.

## If the app closes

Sound and text are written to the disk all the time. After a crash or a power cut, the first page offers the interrupted recording, with everything up to the last second.
Eight hours in stereo are recovered in about half a minute.

## Permissions

| System | Microphone | Sound of the computer |
|---|---|---|
| macOS | The system asks the first time | macOS 14.2 or newer, and the system asks |
| Windows | *Settings, Privacy, Microphone* has to let desktop apps use it | Works with no question |
| Linux | Given by PipeWire or PulseAudio | Needs PipeWire or PulseAudio |

## Limits

- On an Intel Mac with four threads, the first words show after about a second and a half with *Whisper base*, and the text is at most 1.3 s behind. *Large-v3-turbo* takes from
  three to five seconds for each pass on the same processor.
- While a session runs, the queue of tasks waits.
- On Linux with Wayland, the desktop decides if a window can stay above the others. When it does not, use X11 or the rule of windows of your desktop.
- The tests use a file in the place of the microphone. Real devices were not tried on every system yet: see the [known gaps](../engineering-guidelines.md#known-gaps).
