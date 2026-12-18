use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Seek},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub struct Repo {
    pub root: PathBuf,
    pub branch: String,
    pub files: Vec<(String, String)>,
}

pub enum Operation {
    Open,
    Clone(String),
    Init,
    Attach(String),
    Commit(PathBuf, String),
    Pull,
    Push,
}

// Git owns authentication. Never run a shell or put credentials in a URL.
fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut output = tempfile::tempfile()?;
    let mut errors = tempfile::tempfile()?;
    let mut child = cmd
        .arg("-C")
        .arg(dir)
        .args(["--literal-pathspecs", "-c", "color.ui=false"])
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(output.try_clone()?)
        .stderr(errors.try_clone()?)
        .spawn()
        .context("Install Git and make it available on PATH.")?;
    let start = Instant::now();
    let status = loop {
        if let Some(done) = child.try_wait()? {
            break done;
        }
        if start.elapsed() > Duration::from_secs(180) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Git timed out. Check the repository status.");
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    if !status.success() {
        errors.rewind()?;
        let mut message = String::new();
        errors.take(512).read_to_string(&mut message).ok();
        // Remote errors can echo authenticated URLs.
        if message.is_empty() || message.contains("://") || message.contains('@') {
            bail!(
                "Git {} failed. Check credentials, permissions and remote.",
                args[0]
            );
        }
        bail!("{}", message.trim());
    }
    output.rewind()?;
    let mut text = String::new();
    output.take(4_194_305).read_to_string(&mut text)?;
    ensure!(text.len() <= 4_194_304, "Git output exceeds 4 MiB.");
    Ok(text)
}

fn clone_name(url: &str) -> Result<&str> {
    let path = url
        .strip_prefix("https://")
        .context("Use an HTTPS clone URL.")?;
    ensure!(
        !path.contains(['@', '?', '#', '\\', ':']) && !path.chars().any(char::is_whitespace),
        "Use an HTTPS URL without credentials."
    );
    let (host, rest) = path.split_once('/').context("Missing repository name.")?;
    let name = rest
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    let name = name.strip_suffix(".git").unwrap_or(name);
    ensure!(
        !host.is_empty()
            && !name.is_empty()
            && !name.starts_with('.')
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
        "Invalid repository name."
    );
    Ok(name)
}

impl Repo {
    pub fn run(mut dir: PathBuf, op: Operation) -> Result<Self> {
        match op {
            Operation::Clone(url) => {
                let name = clone_name(&url)?;
                ensure!(!dir.join(name).exists(), "Destination already exists.");
                git(&dir, &["clone", "--quiet", "--", &url, name])?;
                dir.push(name);
            }
            Operation::Attach(url) => {
                clone_name(&url)?;
                git(&dir, &["remote", "add", "origin", &url])?;
            }
            Operation::Init => {
                git(&dir, &["init"])?;
            }
            Operation::Commit(file, message) => {
                let file = file.canonicalize()?;
                let name = file
                    .strip_prefix(dir.canonicalize()?)
                    .context("Save this tab in the selected repository.")?
                    .to_str()
                    .context("Invalid file name.")?;
                ensure!(
                    name.to_ascii_lowercase().ends_with(".sql"),
                    "Select a SQL file."
                );
                ensure!(!message.trim().is_empty(), "Enter a commit message.");
                git(&dir, &["add", "--", name])?;
                git(&dir, &["commit", "--only", "-m", &message, "--", name])?;
            }
            Operation::Pull => {
                git(&dir, &["pull", "--ff-only"])?;
            }
            Operation::Push => {
                git(&dir, &["push", "--set-upstream", "origin", "HEAD"])?;
            }
            Operation::Open => {}
        }
        let root = PathBuf::from(
            git(&dir, &["rev-parse", "--show-toplevel"])?.trim_end_matches(['\n', '\r']),
        );
        let branch = git(&root, &["branch", "--show-current"])?.trim().to_owned();
        let status = git(
            &root,
            &[
                "status",
                "--porcelain=v1",
                "--no-renames",
                "-z",
                "--untracked-files=all",
            ],
        )?;
        let changes: HashMap<_, _> = status
            .split_terminator('\0')
            .filter_map(|l| Some((l.get(3..)?, l.get(..2)?.trim())))
            .collect();
        let listing = git(
            &root,
            &[
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ],
        )?;
        let mut files = listing
            .split_terminator('\0')
            .filter(|name| name.to_ascii_lowercase().ends_with(".sql"))
            .map(|name| {
                (
                    name.to_owned(),
                    changes.get(name).copied().unwrap_or("").to_owned(),
                )
            })
            .collect::<Vec<_>>();
        files.sort_by(|a, b| a.1.is_empty().cmp(&b.1.is_empty()).then(a.0.cmp(&b.0)));
        files.dedup();
        Ok(Self {
            root,
            branch,
            files,
        })
    }

    pub fn read(&self, index: usize) -> Result<(PathBuf, String)> {
        let name = &self.files.get(index).context("Refresh the repository.")?.0;
        let path = self.root.join(name);
        let info = fs::symlink_metadata(&path)?;
        ensure!(
            info.is_file() && path.canonicalize()?.starts_with(self.root.canonicalize()?),
            "Choose a regular SQL file inside this repository."
        );
        let mut text = String::new();
        fs::File::open(&path)?
            .take(4_194_305)
            .read_to_string(&mut text)?;
        ensure!(text.len() <= 4_194_304, "SQL file exceeds 4 MiB.");
        Ok((path, text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clone_urls_require_https_without_secrets() {
        for url in [
            "-x",
            "file:///tmp/example",
            "https://key@example.com/q",
            "https://example.com/..",
            "https://example.com/x?token=abc",
        ] {
            assert!(clone_name(url).is_err());
        }
        assert_eq!(
            clone_name("https://example.com/org/repo.git").unwrap(),
            "repo"
        );
    }
    #[test]
    #[ignore = "uses the developer's global Git identity with a disposable local remote"]
    fn commit_and_push_only_the_selected_sql() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("checkout");
        fs::create_dir(&dir)?;
        git(temp.path(), &["init", "--bare", "remote.git"])?;
        let repo = Repo::run(dir.clone(), Operation::Init)?;
        git(&dir, &["remote", "add", "origin", "../remote.git"])?;
        fs::write(dir.join("also.sql"), "SELECT 2;")?;
        git(&dir, &["add", "also.sql"])?;
        let path = dir.join("example 1.sql");
        fs::write(&path, "SELECT 1;")?;
        Repo::run(
            dir.clone(),
            Operation::Commit(path, "Save sample script".into()),
        )?;
        assert_eq!(
            git(&dir, &["ls-tree", "--name-only", "HEAD"])?.trim(),
            "example 1.sql"
        );
        assert_eq!(
            git(&dir, &["diff", "--cached", "--name-only"])?.trim(),
            "also.sql"
        );
        Repo::run(dir.clone(), Operation::Push)?;
        Repo::run(dir.clone(), Operation::Pull)?;
        let remote = git(
            &temp.path().join("remote.git"),
            &["rev-parse", &repo.branch],
        )?;
        assert_eq!(git(&dir, &["rev-parse", "HEAD"])?, remote);
        Ok(())
    }

    #[test]
    fn opens_only_sql_files_in_a_disposable_repository() -> Result<()> {
        let temp = tempfile::tempdir()?;
        fs::write(temp.path().join("a b.sql"), "SELECT 1;")?;
        fs::write(temp.path().join("notes.txt"), "unrelated")?;
        let repo = Repo::run(temp.path().to_owned(), Operation::Init)?;
        assert_eq!(repo.files, vec![("a b.sql".to_string(), "??".to_string())]);
        assert_eq!(repo.read(0)?.1, "SELECT 1;");
        Ok(())
    }
}
