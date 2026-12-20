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
    // Older files have no tag. An untagged profile is written as before.
    #[serde(default, skip_serializing_if = "Environment::is_none")]
    pub environment: Environment,
}

/// A label the user gives a saved connection. Production adds a confirmation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Environment {
    #[default]
    None,
    Development,
    Test,
    Production,
}

impl Environment {
    pub const ALL: [Self; 4] = [Self::None, Self::Development, Self::Test, Self::Production];

    pub fn is_none(&self) -> bool {
        *self == Self::None
    }

    pub fn label(self, t: crate::preferences::Translate) -> &'static str {
        match self {
            Self::None => t("None", "Ninguno"),
            Self::Development => t("Development", "Desarrollo"),
            Self::Test => t("Test", "Pruebas"),
            Self::Production => t("Production", "Producción"),
        }
    }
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
            environment: Environment::None,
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
        hash.finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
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

    /// A saved password is found again only if this key keeps its exact text.
    /// The expected value comes from Python's hashlib over the same bytes, so a
    /// hashing crate update that changed it would strand every saved password.
    #[test]
    fn saved_password_keys_keep_their_exact_text() {
        let profile = Profile {
            auth: Auth::Sql,
            server: "sql.example.test".into(),
            database: "Ventas".into(),
            user: "lector".into(),
            trust: true,
            remember_password: true,
            environment: Environment::None,
        };
        assert_eq!(
            profile.credential_key(),
            "47f09e6cd00d81d86876ef444e5d7543db7eee57fd9fe5f79b938bee291ef3d3"
        );
    }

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
            environment: Environment::None,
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
        let _store = crate::native_store();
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
            environment: Environment::None,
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
    fn environment_tag_loads_old_files_and_saves_only_when_set() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        // A file written before environment tags existed loads unchanged.
        fs::write(
            dir.join("connections.json"),
            br#"[{"auth":"windows","server":"host","database":"","user":"","trust":false,"remember_password":false}]"#,
        )?;
        let old = read(dir)?;
        assert_eq!(old[0].environment, Environment::None);
        write(dir, &[&old[0]])?;
        assert!(!fs::read_to_string(dir.join("connections.json"))?.contains("environment"));
        let tagged = Profile {
            environment: Environment::Production,
            ..old[0].clone()
        };
        write(dir, &[&tagged])?;
        assert!(
            fs::read_to_string(dir.join("connections.json"))?
                .contains(r#""environment": "production""#)
        );
        assert_eq!(read(dir)?, std::slice::from_ref(&tagged));
        // The tag is a label. It never changes where a saved password lives.
        assert_eq!(tagged.credential_key(), old[0].credential_key());
        assert!(tagged.same_login(&old[0]));
        fs::write(
            dir.join("connections.json"),
            br#"[{"auth":"windows","server":"host","database":"","user":"","trust":false,"remember_password":false,"environment":"staging"}]"#,
        )?;
        assert!(read(dir).is_err());
        assert_eq!(
            [
                Environment::Development,
                Environment::Test,
                Environment::Production
            ]
            .map(|e| e.label(crate::preferences::Language::Es.translator())),
            ["Desarrollo", "Pruebas", "Producción"]
        );
        Ok(())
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
            environment: Environment::None,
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
