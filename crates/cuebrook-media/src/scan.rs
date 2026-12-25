use std::fs;
use std::path::{Path, PathBuf};

use cuebrook_core::Format;

/// The media inside what was dropped or chosen, and whether the limit cut the list.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub files: Vec<PathBuf>,
    /// Files of other formats, which are counted and left alone.
    pub ignored: usize,
    /// Folders that could not be opened.
    pub unread: usize,
    pub cut: bool,
}

/// Looks into folders without following links to other folders, so a link to a folder above never makes a circle.
pub fn scan(chosen: &[PathBuf], subfolders: bool, limit: usize) -> Found {
    let mut found = Found::default();
    let mut folders: Vec<PathBuf> = Vec::new();
    for path in chosen {
        if path.is_dir() { folders.push(path.clone()) } else { found.take(path, limit) }
    }
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            found.unread += 1;
            continue;
        };
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => {
                    if subfolders {
                        folders.push(entry.path());
                    }
                }
                Ok(kind) if kind.is_file() || (kind.is_symlink() && entry.path().is_file()) => {
                    found.take(&entry.path(), limit);
                }
                _ => {}
            }
        }
    }
    found.files.sort();
    found.files.dedup();
    found
}

impl Found {
    fn take(&mut self, path: &Path, limit: usize) {
        let format = path.file_name().and_then(|name| Format::from_file_name(&name.to_string_lossy()));
        if format.is_none() {
            self.ignored += 1;
        } else if self.files.len() < limit {
            self.files.push(path.to_owned());
        } else {
            self.cut = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_media_in_folders_and_leaves_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let deep = dir.path().join("Dia 3/câmera");
        fs::create_dir_all(&deep).unwrap();
        for name in ["b.mp4", "a.wav", "notes.txt", "._b.mp4"] {
            fs::write(dir.path().join(name), "").unwrap();
        }
        fs::write(deep.join("c.mov"), "").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.path(), deep.join("above")).unwrap();

        let all = scan(&[dir.path().to_owned(), dir.path().join("a.wav")], true, 100);
        assert_eq!(all.files, [deep.join("c.mov"), dir.path().join("a.wav"), dir.path().join("b.mp4")]);
        assert_eq!((all.ignored, all.unread, all.cut), (2, 0, false));
        assert_eq!(scan(&[dir.path().to_owned()], false, 100).files.len(), 2);
        assert!(scan(&[dir.path().to_owned()], true, 1).cut);
    }
}
