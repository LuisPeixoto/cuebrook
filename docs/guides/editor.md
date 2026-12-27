# Editor

Open a file and go to *Transcription*. Each line is a passage, with its time, who spoke and its state. Below are the waveform, the passages and the words.

## With the keyboard

A whole transcript can be reviewed without the mouse. On Windows and Linux, ⌘ is Ctrl.

| Keys | What they do |
|---|---|
| Ctrl Space | Play or pause |
| ⌘ ↓ and ⌘ ↑ | Next and previous passage. The arrows alone do it too |
| Enter, Esc | Write in the passage, and leave |
| ⌘ Enter | Approve and go on |
| F2 | Next word the engine was not sure of |
| ⌘ R, ⌘ ← | Hear the passage again, go back two seconds |
| ⌘ B, ⌘ J | Split at the word, join with the next |
| ⌘ [ and ⌘ ] | Start and end of the passage where the sound is |
| ⌘ 1 to 9 | Who spoke |
| ⌘ Z, ⌘ ⇧ Z | Undo, redo |

*Settings, Keyboard shortcuts* shows all of them. Click one to change it. A combination that is already taken, by the app or by the system, is pointed out.

## With the mouse

- **Click a word** to hear it. While the sound plays, the word being said is in red. **Two clicks** open the passage for writing.
- **Shift or ⌘ and click** choose many passages, for one action over all of them or to export only them.
- **The right button** has every action of a passage.
- Drag the zoom of the waveform from five seconds to the whole file.

Yellow words are the ones the engine was not sure of. *Only low confidence* shows the passages that have them.

What is typed is saved by itself, after a pause of two and a half seconds and each time you leave the passage.

## Hearing a passage again

*Hear passage again* transcribes only that stretch, with another model or in another language. The new text takes the place of the old one. *Align words again*
keeps your text and only finds when each word is said.

## Speakers

*Speakers* has a name, a role and a colour for each person, how long each one spoke, and who speaks when. Drag a block to another person to correct it. Two people
can become one, and some passages of one can go to a new person. Finding the speakers by the voice comes with phase 8.

## Finding and replacing

⌘ F looks in the file or in the whole project. Before anything changes, each place shows what would leave and what would enter. *Include similar forms* also finds
other endings of the word and one wrong letter. Approved passages are never replaced. In each file it is one change, and one *Undo* brings everything back.

⌘ K looks everywhere: what was said, projects, files, glossaries and commands. A result opens the file at that moment. *Library* has the same search, with filters.

## History

*History* lists every change. Choose one to see what it did, compare any two moments, and bring back a whole version or one passage. The first version is what the
engine heard, and it never changes. The last 5,000 changes of each text are kept.

## Exporting

*Export* writes many languages and many formats at once: SRT, VTT, ASS, SSA, SBV, TXT, DOCX, PDF, CSV, XLSX and JSON. All of the text, the passages chosen in the
editor, or a range of time. The names follow a pattern, such as `{project}_{media}_{language}`.

## Backups and sharing

*Projects, Backup and sharing*:

- **Backup** copies every project, text, history and glossary to a folder that you choose, by hand or once a day while the app is open. The media are not in it. To
  restore, choose one of the list: the library of now stays beside it, with another name.
- **Share a project** makes one `.cuebrook` file, with only the texts, with the light sound, or with the originals. In the other computer it comes in as a new
  project, and the same file can come twice.

A shared file is not encrypted yet. It has everything that was said and the notes, and never the folders of your computer.

## Limits

- Passages in a language that is not the one of the file are found by their text. Short ones say too little to be sure, and count as the main language.
- The first sound after half a minute of silence takes about a fifth of a second to start.
- The search finds up to 200 moments, and replaces in up to 2,000 passages at a time.
