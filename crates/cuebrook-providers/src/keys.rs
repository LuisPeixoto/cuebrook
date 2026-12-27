use std::fmt;

use keyring::{Entry, Error};

use crate::Service;

/// A key. It is never shown, not even by mistake in a message.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(String);

impl Key {
    /// Keys are pasted, and what is copied often brings a space or a line with it.
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        let good = !text.is_empty() && text.len() <= 1024 && text.chars().all(|c| c.is_ascii_graphic());
        good.then(|| Self(text.to_owned()))
    }

    /// Only for who puts it in a request.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(…)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyError {
    /// The system has no place to keep secrets, or it is closed. Keys are not written anywhere else instead.
    NoVault,
    /// The person did not let the app use it.
    Denied,
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for KeyError {}

fn wrong(error: &Error) -> KeyError {
    match error {
        Error::NoStorageAccess(_) => KeyError::Denied,
        _ => KeyError::NoVault,
    }
}

/// The keychain of the system: Credential Manager, Keychain or Secret Service.
#[derive(Debug, Clone)]
pub struct Vault {
    /// Another name in the tests, so they never touch the keys of a person.
    name: String,
}

impl Default for Vault {
    fn default() -> Self {
        Self { name: "Cuebrook".into() }
    }
}

impl Vault {
    pub fn named(name: &str) -> Self {
        Self { name: name.to_owned() }
    }

    fn entry(&self, name: &str) -> Result<Entry, KeyError> {
        Entry::new(&self.name, name).map_err(|error| wrong(&error))
    }

    pub fn get(&self, service: Service) -> Result<Option<Key>, KeyError> {
        self.secret(service.id())
    }

    pub fn set(&self, service: Service, key: &Key) -> Result<(), KeyError> {
        self.set_secret(service.id(), key)
    }

    pub fn remove(&self, service: Service) -> Result<(), KeyError> {
        self.remove_secret(service.id())
    }

    /// A key that is not of one of the services of the app, by the name of who has it.
    pub fn secret(&self, name: &str) -> Result<Option<Key>, KeyError> {
        match self.entry(name)?.get_password() {
            Ok(text) => Ok(Key::new(&text)),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(wrong(&error)),
        }
    }

    pub fn set_secret(&self, name: &str, key: &Key) -> Result<(), KeyError> {
        self.entry(name)?.set_password(key.reveal()).map_err(|error| wrong(&error))
    }

    pub fn remove_secret(&self, name: &str) -> Result<(), KeyError> {
        match self.entry(name)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(wrong(&error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_cleaned_and_never_shown() {
        let key = Key::new("  sk-secret\n").unwrap();
        assert_eq!(key.reveal(), "sk-secret");
        assert!(!format!("{key:?} {:?}", Some(&key)).contains("secret"));
        for bad in ["", "  ", "a b", "a\nb", "ação", &"a".repeat(2000)] {
            assert!(Key::new(bad).is_none(), "{bad:?}");
        }
    }

    /// It uses the keychain of the computer, with a name of its own. The pipeline opens one on Linux before it.
    #[test]
    #[ignore = "uses the keychain of the system"]
    fn the_system_keeps_and_forgets_a_key() {
        let vault = Vault::named(&format!("Cuebrook test {}", std::process::id()));
        assert_eq!(vault.get(Service::Deepgram), Ok(None));
        let key = Key::new("not-a-real-key").unwrap();
        vault.set(Service::Deepgram, &key).unwrap();
        assert_eq!(vault.get(Service::Deepgram), Ok(Some(key)));
        assert_eq!(vault.get(Service::OpenAi), Ok(None), "each service has its own");
        vault.remove(Service::Deepgram).unwrap();
        vault.remove(Service::Deepgram).unwrap();
        assert_eq!(vault.get(Service::Deepgram), Ok(None));
    }
}
