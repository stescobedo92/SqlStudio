//! Per-user connection settings. SQL passwords live only in the OS credential store.
use crate::{
    db::{Auth, Request},
    preferences::Preferences,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub auth: Auth,
    pub server: String,
    pub database: String,
    pub user: String,
    pub trust: bool,
    pub remember_password: bool,
}

impl Profile {
    pub fn demo() -> Self {
        Self {
            auth: Auth::Demo,
            server: "SQLite".into(),
            database: String::new(),
            user: String::new(),
            trust: false,
            remember_password: false,
        }
    }

    pub fn same_login(&self, other: &Self) -> bool {
        self.auth == other.auth
            && self.server == other.server
            && self.database == other.database
            && self.user == other.user
    }

    pub fn request(&self, password: String) -> Request {
        Request::Connect {
            auth: self.auth,
            server: self.server.clone(),
            database: self.database.clone(),
            user: self.user.clone(),
            password,
            trust: self.trust && !self.auth.is_entra(),
        }
    }

    // Bind credential lookups to the entire destination, including its TLS policy.
    // Editing connections.json can't redirect a saved password to another host.
    fn credential_key(&self) -> String {
        let mut hash = Sha256::new();
        for field in [&self.server, &self.database, &self.user] {
            hash.update((field.len() as u64).to_be_bytes());
            hash.update(field.as_bytes());
        }
        hash.update([self.trust as u8]);
        format!("{:x}", hash.finalize())
    }

    fn with_entry<T>(
        &self,
        action: impl FnOnce(keyring::Entry) -> keyring::Result<T>,
    ) -> keyring::Result<T> {
        static LOCK: Mutex<()> = Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        action(keyring::Entry::new(
            "com.stescobedo92.sqlstudio",
            &self.credential_key(),
        )?)
    }

    pub fn saved_request(&self) -> Result<Request> {
        let password = if self.auth == Auth::Sql {
            ensure!(self.remember_password, "SQL password required");
            self.with_entry(|entry| entry.get_password())?
        } else {
            String::new()
        };
        Ok(self.request(password))
    }

    pub fn store_password(&self, password: &str) -> keyring::Result<()> {
        if self.auth == Auth::Sql && self.remember_password {
            self.with_entry(|entry| entry.set_password(password))?;
        }
        Ok(())
    }

    pub fn forget_password(&self) -> keyring::Result<()> {
        if self.auth != Auth::Sql || !self.remember_password {
            return Ok(());
        }
        match self.with_entry(|entry| entry.delete_credential()) {
            Err(keyring::Error::NoEntry) => Ok(()),
            result => result,
        }
    }
}

pub enum Store {
    Local,
    #[cfg(feature = "visual-test")]
    Sandbox(tempfile::TempDir),
}

impl Store {
    fn directory(&self) -> Result<PathBuf> {
        match self {
            Self::Local => Ok(Preferences::directories()
                .context("No configuration directory")?
                .config_local_dir()
                .to_owned()),
            #[cfg(feature = "visual-test")]
            Self::Sandbox(temp) => Ok(temp.path().to_owned()),
        }
    }

    pub fn load(&self) -> Result<Vec<Profile>> {
        read(&self.directory()?)
    }

    pub fn save(&self, profiles: &[&Profile]) -> Result<()> {
        let dir = self.directory()?;
        // Don't replace a damaged file with the fallback workspace.
        read(&dir)?;
        write(&dir, profiles)
    }
}

fn read(dir: &Path) -> Result<Vec<Profile>> {
    let contents = match fs::read(dir.join("connections.json")) {
        Ok(data) => data,
        // An intentionally empty list means that the sample was deleted.
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![Profile::demo()]),
        Err(e) => return Err(e.into()),
    };
    let profiles: Vec<Profile> = serde_json::from_slice(&contents)?;
    for (i, p) in profiles.iter().enumerate() {
        ensure!(
            !p.server.trim().is_empty()
                && (p.auth != Auth::Demo || p == &Profile::demo())
                && (!p.trust || !p.auth.is_entra())
                && (!p.remember_password || p.auth == Auth::Sql)
                && (p.auth != Auth::Sql || !p.user.trim().is_empty())
                && !profiles[..i].iter().any(|q| p.same_login(q)),
            "Invalid connection profile"
        );
    }
    Ok(profiles)
}

fn write(dir: &Path, profiles: &[&Profile]) -> Result<()> {
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut file, profiles)?;
    file.as_file().sync_all()?;
    file.persist(dir.join("connections.json"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_profiles_and_delete_last_including_sample() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        assert_eq!(read(dir)?, [Profile::demo()]);
        let profile = Profile {
            auth: Auth::Sql,
            server: "host".into(),
            database: "Reports".into(),
            user: "reader".into(),
            remember_password: true,
            trust: false,
        };
        let _request = profile.request("do-not-persist".into());
        write(dir, &[&Profile::demo(), &profile])?;
        assert_eq!(read(dir)?, [Profile::demo(), profile.clone()]);
        let data = fs::read_to_string(dir.join("connections.json"))?;
        assert!(!data.contains("do-not-persist") && !data.contains("\"password\""));
        write(dir, &[&profile])?;
        assert_eq!(read(dir)?, [profile]);
        write(dir, &[])?;
        assert!(read(dir)?.is_empty());
        fs::write(dir.join("connections.json"), b"{")?;
        assert!(read(dir).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "uses a temporary entry in the current user's native credential store"]
    fn native_round_trip_with_reloaded_profile() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let test_id = temp
            .path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let p = Profile {
            auth: Auth::Sql,
            server: format!("test-{test_id}.invalid"),
            database: "test".into(),
            user: "test".into(),
            remember_password: true,
            trust: false,
        };
        assert!(p.saved_request().is_err());
        ensure!(matches!(
            p.with_entry(|e| e.get_password()),
            Err(keyring::Error::NoEntry)
        ));
        p.store_password("temporary-test-ñ")?;
        let result = (|| -> Result<()> {
            write(temp.path(), &[&p])?;
            let restored = read(temp.path())?;
            let request = restored[0].saved_request()?;
            ensure!(
                matches!(request,Request::Connect{password,..} if password=="temporary-test-ñ")
            );
            Ok(())
        })();
        p.forget_password()?;
        ensure!(matches!(
            p.with_entry(|e| e.get_password()),
            Err(keyring::Error::NoEntry)
        ));
        result
    }

    #[test]
    fn changing_destination_or_tls_never_reuses_password() {
        let p = Profile {
            auth: Auth::Sql,
            server: "host".into(),
            database: "db".into(),
            user: "me".into(),
            trust: false,
            remember_password: true,
        };
        for different in [
            Profile {
                server: "elsewhere".into(),
                ..p.clone()
            },
            Profile {
                user: "someone".into(),
                ..p.clone()
            },
            Profile {
                database: "other".into(),
                ..p.clone()
            },
            Profile {
                trust: true,
                ..p.clone()
            },
        ] {
            assert_ne!(p.credential_key(), different.credential_key());
        }
    }
}
