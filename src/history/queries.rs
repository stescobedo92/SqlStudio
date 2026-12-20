//! What the user ran from the editor: the SQL text, the server and database
//! names, timing, row counts and the first line of any error. Never a password,
//! token or connection string beyond what the SQL text itself contains. Kept in
//! its own encrypted file with its own key, like the chat archive.
use super::{Id, new_id, update_archive, vault_key};
use crate::{db::Reply, preferences::Preferences};
use anyhow::{Context, Result};
use futures::channel::oneshot;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MAX_ENTRIES: usize = 500;
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
/// Longer scripts keep their beginning and this marker. They can be copied
/// but never reopened as if they were complete.
pub const MAX_SQL: usize = 256 * 1024;
pub const MARKER: &str = "\n-- [SQL Studio history: script truncated]";
const MAX_FILE: u64 = 7 * MAX_BYTES as u64;
const NAME: &str = "query-history";

// No Debug: entries carry SQL text.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: Id,
    /// Unix time in milliseconds.
    pub started: i64,
    pub elapsed: u64,
    /// The server as shown in the explorer. Empty for the local sample.
    pub server: String,
    pub database: String,
    pub sql: String,
    #[serde(default)]
    pub truncated: bool,
    /// Loaded rows per result set.
    #[serde(default)]
    pub rows: Vec<u64>,
    #[serde(default)]
    pub affected: u64,
    /// The first line of the error the driver already redacted.
    #[serde(default)]
    pub error: Option<String>,
}

fn prefix(text: &str, max: usize) -> &str {
    let mut end = max.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

impl Entry {
    pub fn new(started: i64, server: &str, database: &str, sql: &str) -> Self {
        let truncated = sql.len() > MAX_SQL;
        let sql = if truncated {
            format!("{}{MARKER}", prefix(sql, MAX_SQL - MARKER.len()))
        } else {
            sql.to_owned()
        };
        Self {
            id: new_id(),
            started,
            elapsed: 0,
            server: prefix(server, 1024).into(),
            database: prefix(database, 1024).into(),
            sql,
            truncated,
            rows: vec![],
            affected: 0,
            error: None,
        }
    }

    pub fn finish(&mut self, reply: &Reply) {
        self.elapsed = reply.elapsed;
        self.rows = reply
            .sets
            .iter()
            .map(|grid| grid.rows.len() as u64)
            .collect();
        self.affected = reply.affected;
        self.error = reply
            .error
            .as_deref()
            .map(|e| prefix(e.lines().next().unwrap_or_default(), 512).to_owned());
    }

    /// The first line with text, for the list.
    pub fn title(&self) -> &str {
        let line = self
            .sql
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default();
        prefix(line, 400)
    }

    pub fn matches(&self, search: &str) -> bool {
        let search = search.to_lowercase();
        [
            Some(self.sql.as_str()),
            Some(&self.server),
            Some(&self.database),
            self.error.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(|text| text.to_lowercase().contains(&search))
    }

    fn size(&self) -> usize {
        self.sql.len()
            + self.server.len()
            + self.database.len()
            + self.error.as_ref().map_or(0, String::len)
            + 8 * self.rows.len()
            + 64
    }
}

#[derive(Clone)]
pub enum Change {
    Add(Entry),
    Delete(Id),
    Clear,
}

/// Newest first, at most `MAX_ENTRIES` and `MAX_BYTES`. The oldest go first.
pub fn apply(entries: &mut Vec<Entry>, change: &Change) {
    match change {
        Change::Add(entry) => {
            entries.retain(|e| e.id != entry.id);
            entries.insert(0, entry.clone());
            entries.truncate(MAX_ENTRIES);
            let mut size = 0;
            entries.retain(|e| {
                size += e.size();
                size <= MAX_BYTES
            });
        }
        Change::Delete(id) => entries.retain(|e| e.id != *id),
        Change::Clear => entries.clear(),
    }
}

pub async fn sync(changes: Vec<Change>) -> Result<Vec<Entry>> {
    let (send, recv) = oneshot::channel();
    std::thread::Builder::new()
        .name("query-history".into())
        .spawn(move || {
            let _ = send.send((|| {
                let dirs = Preferences::directories().context("Missing history directory")?;
                let entry = keyring::Entry::new("com.stescobedo92.sqlstudio", "query-history-v1")?;
                update(dirs.data_local_dir(), &changes, |create| {
                    vault_key(&entry, create)
                })
            })());
        })?;
    recv.await?
}

fn update(
    dir: &Path,
    changes: &[Change],
    key: impl FnOnce(bool) -> Result<Vec<u8>>,
) -> Result<Vec<Entry>> {
    let create = changes.iter().any(|c| matches!(c, Change::Add(_)));
    update_archive(
        dir,
        NAME,
        MAX_FILE,
        (create, !changes.is_empty()),
        key,
        |entries| {
            for change in changes {
                apply(entries, change);
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Grid;
    use anyhow::ensure;
    use std::fs;

    fn entry(n: u8, sql: &str) -> Entry {
        let mut e = Entry::new(i64::from(n), "localhost", "master", sql);
        e.id = [n; 16];
        e
    }

    #[test]
    fn newest_first_within_entry_and_size_bounds() {
        let mut entries = vec![];
        for n in 0..=255u8 {
            apply(&mut entries, &Change::Add(entry(n, "SELECT 1;")));
        }
        for n in 0..=255u8 {
            let mut e = entry(n, "SELECT 2;");
            e.id[0] = 7;
            e.id[1] = n;
            apply(&mut entries, &Change::Add(e));
        }
        assert_eq!(entries.len(), MAX_ENTRIES);
        assert_eq!(entries[0].sql, "SELECT 2;");
        assert_eq!(entries[0].started, 255);
        assert_eq!(entries.last().unwrap().started, 12);
        // Saving an entry again moves it to the top instead of duplicating it.
        let again = entries[3].clone();
        apply(&mut entries, &Change::Add(again.clone()));
        assert!(entries.len() == MAX_ENTRIES && entries[0] == again);
        let big = "x".repeat(MAX_SQL - 1024);
        for n in 0..20u8 {
            apply(&mut entries, &Change::Add(entry(n, &big)));
        }
        let total: usize = entries.iter().map(Entry::size).sum();
        assert!(total <= MAX_BYTES, "{total}");
        assert!(entries.len() < 20 && entries[0].id == [19; 16]);
        apply(&mut entries, &Change::Delete([19; 16]));
        assert_eq!(entries[0].id, [18; 16]);
        apply(&mut entries, &Change::Clear);
        assert!(entries.is_empty());
    }

    #[test]
    fn long_sql_keeps_its_beginning_and_a_marker() {
        let short = Entry::new(1, "", "main", "SELECT 'é';\nSELECT 2;");
        assert!(!short.truncated && short.sql.ends_with("2;"));
        let long = Entry::new(1, "", "main", &"é".repeat(MAX_SQL));
        assert!(long.truncated);
        assert!(long.sql.len() <= MAX_SQL, "{}", long.sql.len());
        assert!(long.sql.ends_with(MARKER));
        assert!(long.sql.starts_with("éé"));
        assert_eq!(short.title(), "SELECT 'é';");
        let padded = Entry::new(1, "", "", "\n  \n  -- note\nSELECT 1");
        assert_eq!(padded.title(), "-- note");
    }

    #[test]
    fn finishing_keeps_counts_and_only_the_first_error_line() {
        let mut ok = entry(1, "SELECT 1; UPDATE t SET a = 1;");
        let grid = |rows: usize| Grid {
            columns: vec!["a".into()],
            rows: vec![vec![None]; rows],
            kinds: vec![],
            truncated: false,
        };
        ok.finish(&Reply {
            sets: vec![grid(3), grid(0)],
            affected: 7,
            elapsed: 42,
            connected: true,
            ..Default::default()
        });
        assert_eq!(
            (ok.rows.clone(), ok.affected, ok.elapsed),
            (vec![3, 0], 7, 42)
        );
        assert_eq!(ok.error, None);
        let mut failed = entry(2, "SELECT * FROM missing;");
        failed.finish(&Reply {
            error: Some("SQL Server · 208 · line 1\nInvalid object name 'missing'.".into()),
            ..Default::default()
        });
        assert_eq!(failed.error.as_deref(), Some("SQL Server · 208 · line 1"));
        assert!(failed.matches("SQL SERVER") && failed.matches("missing"));
        assert!(failed.matches("MASTER") && !failed.matches("other"));
    }

    #[test]
    fn round_trip_is_encrypted_separately_and_rejects_tampering() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let key = |_| Ok(vec![41; 32]);
        assert!(update(dir.path(), &[], key)?.is_empty());
        assert!(update(dir.path(), &[Change::Clear], key)?.is_empty());
        assert!(!dir.path().join("query-history-v1.bin").exists());
        update(
            dir.path(),
            &[
                Change::Add(entry(1, "SELECT 'Secret value';")),
                Change::Add(entry(2, "SELECT 2;")),
            ],
            key,
        )?;
        let entries = update(dir.path(), &[], key)?;
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].id, [2; 16]);
        let path = dir.path().join("query-history-v1.bin");
        let mut bytes = fs::read(&path)?;
        assert!(!String::from_utf8_lossy(&bytes).contains("Secret"));
        assert!(!dir.path().join("chat-history-v1.bin").exists());
        let wrong = update(dir.path(), &[Change::Add(entry(3, "x"))], |create| {
            ensure!(!create);
            Ok(vec![1; 32])
        });
        assert!(wrong.is_err());
        assert_eq!(bytes, fs::read(&path)?);
        assert_eq!(
            update(dir.path(), &[Change::Delete([1; 16])], key)?.len(),
            1
        );
        bytes = fs::read(&path)?;
        bytes[30] ^= 1;
        fs::write(&path, &bytes)?;
        assert!(update(dir.path(), &[Change::Clear], key).is_err());
        assert_eq!(bytes, fs::read(&path)?);
        Ok(())
    }

    #[test]
    #[ignore = "uses a unique temporary entry in the native credential store"]
    fn reopen_query_history_with_native_key_after_restart() -> Result<()> {
        let _store = crate::native_store();
        let dir = tempfile::tempdir()?;
        let account = format!("query-test-{:032x}", u128::from_le_bytes(new_id()));
        let open = || keyring::Entry::new("com.stescobedo92.sqlstudio", &account);
        let entry_key = open()?;
        ensure!(matches!(
            entry_key.get_secret(),
            Err(keyring::Error::NoEntry)
        ));
        let result = (|| -> Result<Vec<Entry>> {
            update(
                dir.path(),
                &[Change::Add(entry(4, "SELECT 4;"))],
                |create| vault_key(&entry_key, create),
            )?;
            update(dir.path(), &[], |create| vault_key(&open()?, create))
        })();
        entry_key.delete_credential()?;
        assert_eq!(result?[0].sql, "SELECT 4;");
        assert!(
            update(dir.path(), &[Change::Add(entry(5, "x"))], |create| {
                vault_key(&entry_key, create)
            })
            .is_err()
        );
        assert!(matches!(
            entry_key.get_secret(),
            Err(keyring::Error::NoEntry)
        ));
        Ok(())
    }
}
