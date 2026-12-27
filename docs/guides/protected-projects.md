# Projects with a password

An encrypted project only opens with its password. **Without the password, nobody recovers it**: not you, and not us.

## Encrypt a project

*Settings of the project, Privacy, Encrypt this project*. Choose a password of at least eight characters. A sentence of four words is better than one difficult word.

To be asked in every new project, use *Settings, Privacy and storage, Encrypt new projects*.

## Open and close

- *Close now* in the settings of the project, or *Close with its password* in its menu.
- It closes by itself when the app closes, and after 15 minutes without use. That time is in *Settings, Privacy and storage, Lock after*.
- A project with something still being made or recorded waits for it to end.
- Closed projects are at the end of *Projects*. Only the name and the number of files can be seen.

What closes: texts, translations, times, history, analysis, the glossaries that only this project uses, the light copies of the sound and its pictures. **The original video and audio stay where they are,
as they are.** If they are secret too, keep them in an encrypted disk.

## Share a file with a password

*Backup and exchange, Share a project, Protect with a password*. Who gets the file is asked for it. Send the password by another way, and not with the file.

## Backups

A backup has the encrypted projects closed, even when they are open at that moment. They open with the password that they had on that day.

## Without Cuebrook

The files are in the format of [age](https://age-encryption.org), in the folder `sealed` of the data of the app:

```bash
age -d -i <project>.key -o project.zip <project>.age
```

It asks for the password. Inside there is `project.json`, with every text, and the folder `work`.

## Limits

- While a project is open, who uses the computer can read it.
- A duplicate of an encrypted project starts without a password.
- What you exported is a file of yours, and is not encrypted.
- On a drive of flash memory, what was erased can stay for some time in places that no program reaches. The encryption of the system (FileVault, BitLocker, LUKS) covers that.
