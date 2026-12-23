//! Mots de passe des comptes CalDAV, rangés dans le Gestionnaire d'identification Windows
//! (entrée « RustyCalendar CalDAV », nom d'utilisateur = identifiant du compte).
//! Une copie reste en mémoire le temps que l'app tourne, pour éviter de relire le coffre à chaque requête.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use keyring::{Entry, Error};

use super::CalError;

const SERVICE: &str = "RustyCalendar CalDAV";

static CACHE: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn entry(account_id: &str) -> Result<Entry, CalError> {
    Entry::new(SERVICE, account_id).map_err(|e| CalError::keyring(&e.to_string()))
}

pub fn save(account_id: &str, password: &str) -> Result<(), CalError> {
    entry(account_id)?
        .set_password(password)
        .map_err(|e| CalError::keyring(&e.to_string()))?;
    if let Ok(mut cache) = CACHE.lock() {
        cache.insert(account_id.to_string(), password.to_string());
    }
    Ok(())
}

pub fn get(account_id: &str) -> Result<String, CalError> {
    if let Some(p) = CACHE.lock().ok().and_then(|c| c.get(account_id).cloned()) {
        return Ok(p);
    }
    match entry(account_id)?.get_password() {
        Ok(p) => {
            if let Ok(mut cache) = CACHE.lock() {
                cache.insert(account_id.to_string(), p.clone());
            }
            Ok(p)
        }
        Err(Error::NoEntry) => Err(CalError::no_password()),
        Err(e) => Err(CalError::keyring(&e.to_string())),
    }
}

pub fn forget(account_id: &str) -> Result<(), CalError> {
    if let Ok(mut cache) = CACHE.lock() {
        cache.remove(account_id);
    }
    match entry(account_id)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(CalError::keyring(&e.to_string())),
    }
}

/// Pour les tests contre un serveur local, sans coffre système.
#[cfg(test)]
pub fn set_for_tests(account_id: &str, password: &str) {
    CACHE
        .lock()
        .unwrap()
        .insert(account_id.to_string(), password.to_string());
}
