//! Clés de chiffrement du stockage local, rangées dans le Gestionnaire d'identification Windows
//! (entrée « RustyCalendar Vault », nom d'utilisateur = étiquette du jeu de données).
//!
//! Le front (src/vault.ts) chiffre les données sensibles (tâches et événements CalDAV, comptes,
//! copie hors ligne) avec AES-256-GCM ; la clé est générée une seule fois par étiquette et n'est
//! jamais stockée à côté des données chiffrées : hors de ce compte Windows, le contenu du
//! localStorage reste illisible.

use keyring::Entry;

const SERVICE: &str = "RustyCalendar Vault";
/// 32 octets = clé AES-256, rendue en hexadécimal (64 caractères).
const KEY_LEN: usize = 32;

/// Renvoie (ou crée et range dans le coffre) la clé hexadécimale de l'étiquette `tag`.
#[tauri::command]
pub fn vault_key(tag: String) -> Result<String, String> {
    let valid = !tag.is_empty()
        && tag.len() <= 64
        && tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valid {
        return Err(format!("Étiquette de coffre invalide : {tag}"));
    }
    let entry = Entry::new(SERVICE, &tag).map_err(|e| e.to_string())?;
    match entry.get_password() {
        Ok(existing) if existing.len() == KEY_LEN * 2 && existing.chars().all(|c| c.is_ascii_hexdigit()) => Ok(existing),
        Ok(_) => {
            // Coffre corrompu ou écrit par une autre version : on régénère proprement.
            let fresh = generate_key()?;
            entry.set_password(&fresh).map_err(|e| e.to_string())?;
            Ok(fresh)
        }
        Err(keyring::Error::NoEntry) => {
            let fresh = generate_key()?;
            entry.set_password(&fresh).map_err(|e| e.to_string())?;
            Ok(fresh)
        }
        Err(e) => Err(e.to_string()),
    }
}

fn generate_key() -> Result<String, String> {
    let mut bytes = [0u8; KEY_LEN];
    getrandom::fill(&mut bytes).map_err(|e| format!("génération de clé impossible : {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_des_etiquettes() {
        // La validation échoue avant tout accès au coffre, donc testable sans système.
        for tag in ["", "a b", "é", "x".repeat(65).as_str(), "ok;rm -rf", "a/b"] {
            assert!(vault_key(tag.to_string()).is_err(), "étiquette invalide acceptée : {tag:?}");
        }
    }

    #[test]
    fn etiquettes_correctes_ne_paniquent_pas() {
        // Étiquette valide : le coffre système peut être indisponible (CI), mais la fonction
        // doit renvoyer une erreur propre, jamais paniquer.
        let _ = vault_key("events-test".into());
    }
}