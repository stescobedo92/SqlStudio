//! Only completed, public exchanges are archived. Nothing in this format can
//! carry a tool approval, SQL attachment, result grid, API key or login session.
use crate::{preferences::Preferences, profiles::Profile};
use anyhow::{Context, Result, anyhow, ensure};
use chacha20poly1305::{
    Key, XChaCha20Poly1305, XNonce,
    aead::{Aead, Generate, KeyInit},
};
use futures::channel::oneshot;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};

pub mod queries;

pub type Id = [u8; 16];
pub type Scope = [u8; 32];
pub const MAX_TURNS: usize = 100;
pub const MAX_CHAT: usize = 1024 * 1024;
const MAX_CHATS: usize = 50;
const MAX_TOTAL: usize = 8 * MAX_CHAT;
const MAX_FILE: u64 = 56 * MAX_CHAT as u64;
const NONCE: usize = 24;

pub fn new_id() -> Id {
    // The operating system's CSPRNG, as for keys and nonces.
    Id::generate()
}

pub fn scope(profile: &Profile, database: &str) -> Scope {
    let mut hash = Sha256::new();
    for field in [
        profile.auth.label(),
        &profile.server,
        &profile.user,
        database,
    ] {
        hash.update((field.len() as u64).to_be_bytes());
        hash.update(field.as_bytes());
    }
    hash.finalize().into()
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Exchange {
    pub question: String,
    pub answer: String,
    pub followup: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: Id,
    pub scope: Scope,
    pub updated: i64,
    pub provider: String,
    #[serde(default)]
    pub model: Option<String>,
    pub ask_only: bool,
    pub turns: Vec<Exchange>,
}

impl Session {
    pub fn title(&self) -> String {
        self.turns
            .iter()
            .find(|t| !t.followup)
            .or_else(|| self.turns.first())
            .map(|t| {
                t.question
                    .chars()
                    .take(150)
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default()
    }

    fn size(&self) -> usize {
        self.turns
            .iter()
            .map(|t| t.question.len() + t.answer.len())
            .sum()
    }
}

#[derive(Clone)]
pub enum Change {
    Save(Session),
    Delete(Id),
}

pub fn apply(sessions: &mut Vec<Session>, change: &Change) {
    let id = match change {
        Change::Save(session) => session.id,
        Change::Delete(id) => *id,
    };
    sessions.retain(|s| s.id != id);
    if let Change::Save(session) = change {
        sessions.insert(0, session.clone());
        let mut size = 0;
        sessions.truncate(MAX_CHATS);
        sessions.retain(|s| {
            size += s.size();
            size <= MAX_TOTAL
        });
    }
}

pub async fn sync(changes: Vec<Change>) -> Result<Vec<Session>> {
    let (send, recv) = oneshot::channel();
    std::thread::Builder::new()
        .name("chat-history".into())
        .spawn(move || {
            let _ = send.send((|| {
                let dirs = Preferences::directories().context("Missing history directory")?;
                let entry = keyring::Entry::new("com.stescobedo92.sqlstudio", "chat-history-v1")?;
                update(dirs.data_local_dir(), &changes, |create| {
                    vault_key(&entry, create)
                })
            })());
        })?;
    recv.await?
}

fn vault_key(entry: &keyring::Entry, create: bool) -> Result<Vec<u8>> {
    match entry.get_secret() {
        Ok(secret) => Ok(secret),
        Err(keyring::Error::NoEntry) if create => {
            let secret = Key::generate();
            entry.set_secret(secret.as_slice())?;
            Ok(secret.to_vec())
        }
        Err(e) => Err(e.into()),
    }
}

// Serialize read-modify-write across windows and processes. Never replace a
// missing key for an existing archive or overwrite a file we cannot verify.
fn update(
    dir: &Path,
    changes: &[Change],
    key: impl FnOnce(bool) -> Result<Vec<u8>>,
) -> Result<Vec<Session>> {
    fs::create_dir_all(dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .read(true)
        .open(dir.join("chat-history.lock"))?;
    lock.lock()?;
    let path = dir.join("chat-history-v1.bin");
    let exists = path.try_exists()?;
    if !exists && !changes.iter().any(|c| matches!(c, Change::Save(_))) {
        return Ok(vec![]);
    }
    let cipher = XChaCha20Poly1305::new_from_slice(&key(!exists)?)
        .map_err(|_| anyhow!("Invalid history key"))?;
    let mut sessions: Vec<Session> = if exists {
        ensure!(fs::metadata(&path)?.len() <= MAX_FILE, "Oversized history");
        let bytes = fs::read(&path)?;
        ensure!(bytes.len() >= NONCE + 16, "Incomplete history");
        let (nonce, body) = bytes.split_at(NONCE);
        let data = cipher
            .decrypt(
                &XNonce::try_from(nonce).map_err(|_| anyhow!("Incomplete history"))?,
                body,
            )
            .map_err(|_| anyhow!("Cannot authenticate history"))?;
        serde_json::from_slice(&data)?
    } else {
        vec![]
    };
    if !changes.is_empty() {
        for change in changes {
            apply(&mut sessions, change);
        }
        let nonce = XNonce::generate();
        let bytes = cipher
            .encrypt(&nonce, serde_json::to_vec(&sessions)?.as_slice())
            .map_err(|_| anyhow!("Cannot encrypt history"))?;
        ensure!(
            bytes.len() + NONCE <= MAX_FILE as usize,
            "Oversized history"
        );
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(&nonce)?;
        file.write_all(&bytes)?;
        file.as_file().sync_all()?;
        file.persist(&path)?;
    }
    Ok(sessions)
}

/// The scheme of `update` for another archive, with its own lock, file and
/// key: XChaCha20-Poly1305, a fresh random nonce per write and an atomic
/// replace. `create` allows a new archive. With `write` unset, it only reads.
fn update_archive<T: Serialize + serde::de::DeserializeOwned>(
    dir: &Path,
    name: &str,
    max_file: u64,
    (create, write): (bool, bool),
    key: impl FnOnce(bool) -> Result<Vec<u8>>,
    change: impl FnOnce(&mut Vec<T>),
) -> Result<Vec<T>> {
    fs::create_dir_all(dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .read(true)
        .open(dir.join(format!("{name}.lock")))?;
    lock.lock()?;
    let path = dir.join(format!("{name}-v1.bin"));
    let exists = path.try_exists()?;
    if !exists && !create {
        return Ok(vec![]);
    }
    let cipher = XChaCha20Poly1305::new_from_slice(&key(!exists)?)
        .map_err(|_| anyhow!("Invalid history key"))?;
    let mut items: Vec<T> = if exists {
        ensure!(fs::metadata(&path)?.len() <= max_file, "Oversized history");
        let bytes = fs::read(&path)?;
        ensure!(bytes.len() >= NONCE + 16, "Incomplete history");
        let (nonce, body) = bytes.split_at(NONCE);
        let data = cipher
            .decrypt(
                &XNonce::try_from(nonce).map_err(|_| anyhow!("Incomplete history"))?,
                body,
            )
            .map_err(|_| anyhow!("Cannot authenticate history"))?;
        serde_json::from_slice(&data)?
    } else {
        vec![]
    };
    if write {
        change(&mut items);
        let nonce = XNonce::generate();
        let bytes = cipher
            .encrypt(&nonce, serde_json::to_vec(&items)?.as_slice())
            .map_err(|_| anyhow!("Cannot encrypt history"))?;
        ensure!(
            bytes.len() + NONCE <= max_file as usize,
            "Oversized history"
        );
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(&nonce)?;
        file.write_all(&bytes)?;
        file.as_file().sync_all()?;
        file.persist(&path)?;
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    /// Saved chats belong to a connection by this hash. The expected value comes
    /// from Python's hashlib, so a hashing crate update can't silently orphan them.
    #[test]
    fn chat_scopes_keep_their_exact_bytes() {
        let profile = Profile {
            auth: crate::db::Auth::Sql,
            server: "sql.example.test".into(),
            user: "lector".into(),
            ..Profile::demo()
        };
        assert_eq!(
            scope(&profile, "Ventas").to_vec(),
            hex("639ebb8fae1ee0a8be329db8f2522f579eb536a005c04043f6abf190be65ffe1")
        );
    }

    /// Archives written by earlier versions must open after a cipher crate
    /// update. The ciphertext comes from PyCryptodome's XChaCha20-Poly1305, an
    /// independent implementation, for a fixed key, nonce and archive text.
    #[test]
    fn archives_from_earlier_versions_still_open() {
        let key = hex("808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f");
        let nonce = hex("404142434445464748494a4b4c4d4e4f5051525354555657");
        let text = br#"[{"title":"Pregunta sensible","sql":"SELECT 1"}]"#;
        let sealed = hex(concat!(
            "aa7751803284983fd928558384cbfa205c33134e7621f29fa3d8996960792fbb",
            "71503247093eda317490b5695fb12307e53f451896a312119f94a0538160b5c7"
        ));
        let cipher = XChaCha20Poly1305::new_from_slice(&key).unwrap();
        let nonce = &XNonce::try_from(nonce.as_slice()).unwrap();
        assert_eq!(cipher.decrypt(nonce, sealed.as_slice()).unwrap(), text);
        assert_eq!(cipher.encrypt(nonce, text.as_slice()).unwrap(), sealed);
    }

    fn save(id: u8, updated: i64) -> Change {
        Change::Save(Session {
            id: [id; 16],
            scope: scope(&Profile::demo(), "main"),
            updated,
            provider: "claude-code".into(),
            model: None,
            ask_only: false,
            turns: vec![Exchange {
                question: "Sensitive\n  question".into(),
                answer: "Visible answer".into(),
                followup: false,
            }],
        })
    }

    #[test]
    fn round_trip_rejects_tampering_and_wrong_keys_without_overwrite() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let update_here = |changes: &[Change]| update(dir.path(), changes, |_| Ok(vec![37; 32]));
        assert!(update_here(&[])?.is_empty());
        update_here(&[save(1, 1), save(2, 2)])?;
        update_here(&[save(1, 3)])?;
        let sessions = update_here(&[])?;
        assert_eq!(sessions.len(), 2);
        assert_eq!(sessions[0].updated, 3);
        assert_eq!(sessions[0].title(), "Sensitive question");
        let path = dir.path().join("chat-history-v1.bin");
        let mut bytes = fs::read(&path)?;
        assert!(!String::from_utf8_lossy(&bytes).contains("Sensitive"));
        assert!(
            update(dir.path(), &[save(3, 4)], |create| {
                assert!(!create);
                Ok(vec![1; 32])
            })
            .is_err()
        );
        assert_eq!(bytes, fs::read(&path)?);
        assert_eq!(update_here(&[Change::Delete([1; 16])])?.len(), 1);
        assert_eq!(update_here(&[])?[0].id, [2; 16]);
        bytes[0] ^= 1;
        fs::write(&path, &bytes)?;
        assert!(update_here(&[save(4, 5)]).is_err());
        assert_eq!(bytes, fs::read(&path)?);
        fs::write(&path, [0; 8])?;
        assert!(update_here(&[]).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "uses a unique temporary entry in the native credential store"]
    fn reopen_with_native_key_after_restart() -> Result<()> {
        let _store = crate::native_store();
        let dir = tempfile::tempdir()?;
        let account = format!("chat-test-{:032x}", u128::from_le_bytes(new_id()));
        let open = || keyring::Entry::new("com.stescobedo92.sqlstudio", &account);
        let entry = open()?;
        ensure!(matches!(entry.get_secret(), Err(keyring::Error::NoEntry)));
        let result = (|| -> Result<Vec<Session>> {
            update(dir.path(), &[save(4, 1)], |create| {
                vault_key(&entry, create)
            })?;
            update(dir.path(), &[], |create| vault_key(&open()?, create))
        })();
        entry.delete_credential()?;
        assert_eq!(result?[0].title(), "Sensitive question");
        assert!(
            update(dir.path(), &[save(1, 2)], |create| vault_key(
                &entry, create
            ))
            .is_err()
        );
        assert!(matches!(entry.get_secret(), Err(keyring::Error::NoEntry)));
        Ok(())
    }

    #[test]
    fn bounded_history_and_separate_destinations() {
        let mut sessions = vec![];
        for i in 0..60 {
            apply(&mut sessions, &save(i, i.into()));
        }
        assert_eq!(sessions.len(), MAX_CHATS);
        assert_eq!(sessions[0].id, [59; 16]);
        let mut p = Profile::demo();
        let a = scope(&p, "db");
        assert_ne!(a, scope(&p, "db2"));
        p.user = "another user".into();
        assert_ne!(a, scope(&p, "db"));
        let b = scope(&p, "db");
        p.server = "another server".into();
        assert_ne!(b, scope(&p, "db"));
    }
}
