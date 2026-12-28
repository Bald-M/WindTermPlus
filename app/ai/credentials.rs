//! API keys, stored per service address in the system credential manager.
use crate::language::UiError;
use std::{
    collections::HashMap,
    fmt,
    sync::{Arc, Mutex},
};

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Secret(String);

impl Secret {
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        (!text.is_empty()).then(|| Self(text.into()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

pub(crate) trait Vault: Send + Sync {
    fn get(&self, account: &str) -> Result<Option<Secret>, UiError>;
    fn set(&self, account: &str, secret: &Secret) -> Result<(), UiError>;
    fn delete(&self, account: &str) -> Result<(), UiError>;
}

/// macOS Keychain, Secret Service or Windows Credential Manager.
#[derive(Default)]
pub(crate) struct System {
    // Avoid another authorization prompt for every request in this run.
    known: Mutex<HashMap<String, Secret>>,
}

fn entry(account: &str) -> Result<keyring::Entry, UiError> {
    keyring::Entry::new("WindTermPlus AI", account).map_err(failed)
}

// Never include the error's payload: `BadEncoding` carries the stored bytes.
fn failed(e: keyring::Error) -> UiError {
    let error = UiError::new(
        "Cannot access the system credential store",
        "无法访问系统凭据存储",
    );
    match e {
        keyring::Error::PlatformFailure(e) | keyring::Error::NoStorageAccess(e) => {
            error.with_detail(e)
        }
        _ => error,
    }
}

impl Vault for System {
    fn get(&self, account: &str) -> Result<Option<Secret>, UiError> {
        if let Some(secret) = self.known.lock().unwrap().get(account) {
            return Ok(Some(secret.clone()));
        }
        match entry(account)?.get_password() {
            Ok(text) => {
                let secret = Secret::new(&text);
                if let Some(secret) = &secret {
                    self.known
                        .lock()
                        .unwrap()
                        .insert(account.into(), secret.clone());
                }
                Ok(secret)
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(failed(e)),
        }
    }

    fn set(&self, account: &str, secret: &Secret) -> Result<(), UiError> {
        entry(account)?
            .set_password(secret.expose())
            .map_err(failed)?;
        self.known
            .lock()
            .unwrap()
            .insert(account.into(), secret.clone());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), UiError> {
        self.known.lock().unwrap().remove(account);
        match entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(failed(e)),
        }
    }
}

/// Keeps keys for this window only. Used when no settings profile is available
/// and by the tests, which must never touch a real credential store.
#[derive(Default)]
pub(crate) struct Memory(Mutex<HashMap<String, Secret>>);

impl Vault for Memory {
    fn get(&self, account: &str) -> Result<Option<Secret>, UiError> {
        Ok(self.0.lock().unwrap().get(account).cloned())
    }

    fn set(&self, account: &str, secret: &Secret) -> Result<(), UiError> {
        self.0
            .lock()
            .unwrap()
            .insert(account.into(), secret.clone());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), UiError> {
        self.0.lock().unwrap().remove(account);
        Ok(())
    }
}

pub(crate) type Shared = Arc<dyn Vault>;
