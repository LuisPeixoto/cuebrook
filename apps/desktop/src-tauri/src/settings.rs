//! What the user chose in Settings, kept in one small JSON file inside the data folder.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const FILE: &str = "settings.json";
/// The settings are a handful of short values. Anything bigger is a damaged or hostile file.
const MAX_BYTES: usize = 64 * 1024;

/// The folder where the app keeps everything. `CUEBROOK_HOME` replaces it in tests and demonstrations.
pub fn data_dir() -> Option<PathBuf> {
    match std::env::var_os("CUEBROOK_HOME") {
        Some(home) if !home.is_empty() => Some(PathBuf::from(home)),
        _ => dirs::data_dir().map(|dir| dir.join("Cuebrook")),
    }
}

/// Reads the settings. A file that is missing is `None`; one that cannot be used is an error, so the caller can say so.
pub fn load(dir: &Path) -> Result<Option<String>, String> {
    let path = dir.join(FILE);
    let size = match fs::metadata(&path) {
        Ok(data) => data.len(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("The settings could not be read: {error}.")),
    };
    if size > MAX_BYTES as u64 {
        return Err("The settings file is too large to be ours.".into());
    }
    let text = fs::read_to_string(&path).map_err(|error| format!("The settings could not be read: {error}."))?;
    validate(&text)?;
    Ok(Some(text))
}

/// Writes to a new file and swaps it with the old one, so a crash never leaves half a file.
pub fn save(dir: &Path, text: &str) -> Result<(), String> {
    validate(text)?;
    let write = || -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let fresh = dir.join(format!("{FILE}.new"));
        let mut file = fs::File::create(&fresh)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&fresh, dir.join(FILE))
    };
    write().map_err(|error| format!("The settings could not be saved: {error}."))
}

fn validate(text: &str) -> Result<(), String> {
    if text.len() > MAX_BYTES {
        return Err("The settings are too large.".into());
    }
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(serde_json::Value::Object(_)) => Ok(()),
        _ => Err("The settings are not valid.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_is_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("not/created yet");
        assert_eq!(load(&home), Ok(None));
        save(&home, r#"{"language":"pt-BR"}"#).unwrap();
        save(&home, r#"{"language":"en"}"#).unwrap();
        assert_eq!(load(&home), Ok(Some(r#"{"language":"en"}"#.into())));
        assert_eq!(fs::read_dir(&home).unwrap().count(), 1, "no temporary file stays behind");
    }

    #[test]
    fn a_refused_save_keeps_the_good_file() {
        let dir = tempfile::tempdir().unwrap();
        save(dir.path(), "{}").unwrap();
        for bad in ["", "[]", "{", "null"] {
            assert!(save(dir.path(), bad).is_err(), "{bad:?} was accepted");
        }
        assert!(save(dir.path(), &format!(r#"{{"a":"{}"}}"#, "x".repeat(MAX_BYTES))).is_err());
        assert_eq!(load(dir.path()), Ok(Some("{}".into())));
    }

    #[test]
    fn a_damaged_file_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(FILE), "{\"language\":").unwrap();
        assert!(load(dir.path()).is_err());
        fs::write(dir.path().join(FILE), "x".repeat(MAX_BYTES + 1)).unwrap();
        assert!(load(dir.path()).unwrap_err().contains("too large"));
        fs::write(dir.path().join(FILE), [0xff, 0xfe]).unwrap();
        assert!(load(dir.path()).is_err());
    }
}
