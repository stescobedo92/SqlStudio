use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{HashMap, HashSet},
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
    /// This call cloned or initialized it, so it holds nothing from a third party.
    pub created: bool,
    /// Where Pull and Push go, without a scheme, user name or password.
    pub pull_from: String,
    pub push_to: Vec<String>,
}

// A URL that another machine serves. Git hands a path, a file:// URL or a
// transport helper (name::address) to a program on this computer, and a push
// to a repository on disk runs that repository's own hooks.
fn remote_url(url: &str) -> bool {
    for scheme in ["https://", "http://", "ssh://", "git://"] {
        if let Some(rest) = url.strip_prefix(scheme) {
            return !rest.is_empty() && !rest.starts_with(['/', '-']);
        }
    }
    if url.contains("://") {
        return false;
    }
    // [user@]host:path. Git reads it this way when the colon comes before any
    // slash, unless the host is a drive letter.
    let Some((host, path)) = url.split_once(':') else {
        return false;
    };
    host.chars().count() > 1
        && !host.starts_with('-')
        && !host.contains(['/', '\\'])
        && !path.starts_with(':')
}

fn destination(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.find('/').unwrap_or(rest.len());
    let rest = rest[..host].rfind('@').map_or(rest, |at| &rest[at + 1..]);
    rest.chars().take(80).collect()
}

// The URLs Git resolves for origin, from its settings, the legacy remotes
// and branches files, and any insteadOf rewrite.
fn origin(dir: &Path, push: bool) -> Result<Vec<String>> {
    let mut args = vec!["remote", "get-url", "--all"];
    if push {
        args.push("--push");
    }
    args.push("origin");
    Ok(probe(dir, &args)?.lines().map(str::to_owned).collect())
}

/// A repository whose own settings or hooks would make Git run programs.
/// Nothing has run yet. The operation waits for the user's decision.
pub struct Review {
    pub dir: PathBuf,
    pub root: PathBuf,
    pub findings: Vec<String>,
    pub op: Operation,
}

impl Review {
    /// One dialog line: the first findings and how many more there are.
    pub fn summary(&self) -> String {
        let mut line = String::new();
        let mut shown = 0;
        for item in &self.findings {
            if shown > 0 && line.chars().count() + item.chars().count() + 3 > 50 {
                break;
            }
            if shown > 0 {
                line.push_str(" · ");
            }
            line.push_str(item);
            shown += 1;
        }
        if shown < self.findings.len() {
            line.push_str(&format!(" · +{}", self.findings.len() - shown));
        }
        line
    }
}

pub enum Outcome {
    Ready(Repo),
    Review(Review),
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

// An operation the user asked for. It can run the hooks of a repository that
// passed the review or that the user trusts.
fn git(dir: &Path, args: &[&str]) -> Result<String> {
    run(dir, args, false)
}

// Looking at a repository runs nothing from it and contacts no remote. Git
// skips the fsmonitor command and leaves the index alone, so
// post-index-change never starts.
fn probe(dir: &Path, args: &[&str]) -> Result<String> {
    run(dir, args, true)
}

// Git owns authentication. Never run a shell or put credentials in a URL.
fn run(dir: &Path, args: &[&str], probe: bool) -> Result<String> {
    let mut cmd = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut output = tempfile::tempfile()?;
    let mut errors = tempfile::tempfile()?;
    cmd.arg("-C").arg(dir).args([
        "--literal-pathspecs",
        "-c",
        "color.ui=false",
        // A folder that merely looks like a bare repository is not one.
        "-c",
        "safe.bareRepository=explicit",
        // Git never enters a submodule for the app. The review covered only
        // the top repository, never the settings and hooks of a nested one.
        "-c",
        "submodule.recurse=false",
        "-c",
        "fetch.recurseSubmodules=false",
        "-c",
        "push.recurseSubmodules=no",
    ]);
    if probe {
        // Nor does it fetch an object a partial clone lacks from its remote.
        cmd.args(["-c", "core.fsmonitor=false"])
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_NO_LAZY_FETCH", "1");
    }
    let mut child = cmd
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

// Local settings that only describe the repository. Any other key waits for
// the user's decision, since many of them name a program for Git to run.
fn plain(key: &str) -> bool {
    let Some((section, rest)) = key.split_once('.') else {
        return false;
    };
    // remote.origin.url has a subsection. core.bare has none.
    let (scope, name) = match rest.rsplit_once('.') {
        Some((scope, name)) => (Some(scope), name),
        None => (None, rest),
    };
    match (section, scope) {
        ("core", None) => matches!(
            name,
            "repositoryformatversion"
                | "filemode"
                | "bare"
                | "logallrefupdates"
                | "symlinks"
                | "ignorecase"
                | "precomposeunicode"
                | "autocrlf"
                | "eol"
                | "safecrlf"
                | "longpaths"
                | "quotepath"
                | "hidedotfiles"
                | "fscache"
                | "worktree"
                | "sparsecheckout"
                | "sparsecheckoutcone"
                | "untrackedcache"
                | "splitindex"
                | "preloadindex"
                | "trustctime"
                | "checkstat"
                | "sharedrepository"
                | "abbrev"
                | "compression"
        ),
        ("user", None) => matches!(name, "name" | "email" | "signingkey"),
        ("init", None) => name == "defaultbranch",
        ("commit" | "tag", None) => name == "gpgsign",
        ("gpg", None) => name == "format",
        ("pull", None) => matches!(name, "rebase" | "ff"),
        ("push", None) => matches!(name, "default" | "autosetupremote" | "followtags"),
        ("fetch", None) => matches!(name, "prune" | "prunetags"),
        ("merge", None) => matches!(name, "ff" | "conflictstyle"),
        ("rebase", None) => matches!(name, "autostash" | "autosquash"),
        ("extensions", None) => matches!(
            name,
            "objectformat" | "refstorage" | "preciousobjects" | "noop"
        ),
        ("lfs", None) => name == "repositoryformatversion",
        ("lfs", Some(_)) => name == "access",
        ("remote", Some(_)) => matches!(
            name,
            "url"
                | "pushurl"
                | "fetch"
                | "push"
                | "tagopt"
                | "prune"
                | "prunetags"
                | "mirror"
                | "skipdefaultupdate"
                | "gh-resolved"
        ),
        ("submodule", Some(_)) => matches!(name, "url" | "active" | "branch" | "path" | "ignore"),
        ("branch", Some(_)) => true,
        // Git runs maintenance after a commit or a pull, so these are listed
        // one by one: gc.recentObjectsHook names a command.
        ("gc", None) => matches!(
            name,
            "auto"
                | "autopacklimit"
                | "autodetach"
                | "packrefs"
                | "pruneexpire"
                | "worktreepruneexpire"
                | "reflogexpire"
                | "reflogexpireunreachable"
                | "rerereresolved"
                | "rerereunresolved"
                | "aggressivedepth"
                | "aggressivewindow"
                | "bigpackthreshold"
                | "writecommitgraph"
                | "logexpiry"
                | "cruftpacks"
                | "maxcruftsize"
        ),
        ("gc", Some(_)) => matches!(name, "reflogexpire" | "reflogexpireunreachable"),
        ("maintenance", None) => matches!(name, "auto" | "autodetach" | "strategy"),
        ("maintenance", Some(_)) => matches!(name, "enabled" | "schedule" | "auto" | "batchsize"),
        // No setting in these sections names a program or a destination.
        ("color" | "gui" | "advice" | "pack" | "index" | "feature" | "status" | "log", _) => true,
        _ => false,
    }
}

// What the repository itself asks Git to run or reach. Reading its settings
// and listing its hooks folder starts none of it.
fn review(root: &Path) -> Result<Vec<String>> {
    let keys = probe(root, &["config", "--local", "--list", "--name-only", "-z"])?;
    let mut found: Vec<String> = keys
        .split_terminator('\0')
        .filter(|key| !plain(key))
        .map(|key| key.chars().take(48).collect())
        .collect();
    // Git answers with a path relative to the root, or with an absolute one.
    let common = probe(root, &["rev-parse", "--git-common-dir"])?;
    let hooks = root
        .join(common.trim_end_matches(['\n', '\r']))
        .join("hooks");
    if let Ok(entries) = fs::read_dir(hooks) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".sample") {
                let name: String = name.chars().take(40).collect();
                found.push(format!("hooks/{name}"));
            }
        }
    }
    // A repository without origin has nothing to push to, and Push refuses it.
    if origin(root, true).is_ok_and(|urls| urls.iter().any(|url| !remote_url(url))) {
        found.push("remote origin (local)".into());
    }
    found.sort();
    found.dedup();
    Ok(found)
}

impl Repo {
    pub fn run(mut dir: PathBuf, op: Operation, trusted: &HashSet<PathBuf>) -> Result<Outcome> {
        // A repository made here holds only what Git and the user's own
        // template put in it. Nothing from a third party is inside yet.
        let mut created = false;
        match &op {
            Operation::Clone(url) => {
                let name = clone_name(url)?;
                ensure!(!dir.join(name).exists(), "Destination already exists.");
                git(&dir, &["clone", "--quiet", "--", url, name])?;
                dir.push(name);
                created = true;
            }
            Operation::Init if !dir.join(".git").exists() => {
                git(&dir, &["init"])?;
                created = true;
            }
            Operation::Attach(url) => {
                clone_name(url)?;
            }
            _ => {}
        }
        let root = PathBuf::from(
            probe(&dir, &["rev-parse", "--show-toplevel"])?.trim_end_matches(['\n', '\r']),
        );
        if !created && !trusted.contains(&root) {
            let findings = review(&root)?;
            if !findings.is_empty() {
                return Ok(Outcome::Review(Review {
                    dir,
                    root,
                    findings,
                    op,
                }));
            }
        }
        match op {
            Operation::Attach(url) => {
                git(&dir, &["remote", "add", "origin", &url])?;
            }
            Operation::Init if !created => {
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
                // Without that remote, Git reads "origin" as a folder path.
                ensure!(
                    origin(&dir, true).is_ok_and(|urls| !urls.is_empty()),
                    "Add a remote named origin."
                );
                git(&dir, &["push", "--set-upstream", "origin", "HEAD"])?;
            }
            Operation::Open | Operation::Clone(_) | Operation::Init => {}
        }
        let branch = probe(&root, &["branch", "--show-current"])?
            .trim()
            .to_owned();
        let status = probe(
            &root,
            &[
                "status",
                "--porcelain=v1",
                "--no-renames",
                "-z",
                "--untracked-files=all",
                // Checking a submodule runs Git inside it with its own filters.
                "--ignore-submodules=all",
            ],
        )?;
        let changes: HashMap<_, _> = status
            .split_terminator('\0')
            .filter_map(|l| Some((l.get(3..)?, l.get(..2)?.trim())))
            .collect();
        let listing = probe(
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
        // Fetch reads the first URL. Push sends the commits to every one.
        let pull_from = origin(&root, false)
            .ok()
            .and_then(|urls| urls.first().map(|url| destination(url)))
            .unwrap_or_default();
        let push_to = origin(&root, true)
            .map(|urls| urls.iter().map(|url| destination(url)).collect())
            .unwrap_or_default();
        Ok(Outcome::Ready(Self {
            root,
            branch,
            files,
            created,
            pull_from,
            push_to,
        }))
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

    fn ready(outcome: Outcome) -> Repo {
        match outcome {
            Outcome::Ready(repo) => repo,
            Outcome::Review(review) => panic!("needs review: {:?}", review.findings),
        }
    }

    // Builds a fixture the way a third party would: plain Git, a throwaway
    // identity, and local submodule URLs allowed.
    fn setup(dir: &Path, args: &[&str]) -> Result<()> {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "init.defaultBranch=main",
                "-c",
                "protocol.file.allow=always",
                "-c",
                "advice.addEmbeddedRepo=false",
            ])
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null())
            .output()?;
        ensure!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(())
    }

    // A path the shell that runs Git commands accepts on every platform.
    fn sh_path(path: &Path) -> String {
        path.to_string_lossy().replace('\\', "/")
    }

    fn toplevel(dir: &Path) -> Result<PathBuf> {
        Ok(PathBuf::from(
            probe(dir, &["rev-parse", "--show-toplevel"])?.trim_end_matches(['\n', '\r']),
        ))
    }

    // A repository with one committed script, as a third party's archive holds it.
    fn archive(temp: &Path) -> Result<PathBuf> {
        let dir = temp.join("checkout");
        fs::create_dir_all(&dir)?;
        setup(&dir, &["init"])?;
        fs::write(dir.join("a.sql"), "SELECT 1;")?;
        setup(&dir, &["add", "a.sql"])?;
        setup(&dir, &["commit", "-m", "one"])?;
        Ok(dir)
    }

    // A bare repository inside the checkout whose pre-receive hook leaves a marker.
    fn receiver(dir: &Path, name: &str, marker: &Path) -> Result<()> {
        setup(dir, &["init", "--bare", name])?;
        let path = dir.join(name).join("hooks/pre-receive");
        let marker = sh_path(marker);
        fs::write(&path, format!("#!/bin/sh\necho run > '{marker}'\n"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        }
        Ok(())
    }

    // A hook that leaves a file beside the checkout if Git ever runs it.
    fn hook(dir: &Path, name: &str, marker: &str) -> Result<()> {
        let path = dir.join(".git/hooks").join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, format!("#!/bin/sh\necho run > ../{marker}\n"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        }
        Ok(())
    }

    #[test]
    fn asks_before_using_a_repository_that_defines_git_commands() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("checkout");
        fs::create_dir(&dir)?;
        fs::write(dir.join("a.sql"), "SELECT 1;")?;
        let nobody = HashSet::new();
        assert!(ready(Repo::run(dir.clone(), Operation::Init, &nobody)?).created);
        // Stage the file and touch it, so that a status call has an index to refresh.
        git(&dir, &["add", "--", "a.sql"])?;
        fs::write(dir.join("a.sql"), "SELECT 1;")?;
        // What an extracted archive or a shared folder can carry inside .git.
        let command = "echo run > ../fsmonitor-ran; false";
        git(&dir, &["config", "core.fsmonitor", command])?;
        hook(&dir, "post-index-change", "hook-ran")?;

        let Outcome::Review(review) = Repo::run(dir.clone(), Operation::Open, &nobody)? else {
            panic!("opened without asking");
        };
        assert!(review.findings.contains(&"core.fsmonitor".to_string()));
        assert!(
            review
                .findings
                .contains(&"hooks/post-index-change".to_string())
        );
        assert!(matches!(review.op, Operation::Open));

        // After the user's decision the files are listed, and looking still runs nothing.
        let trusted = HashSet::from([review.root.clone()]);
        let repo = ready(Repo::run(dir.clone(), Operation::Open, &trusted)?);
        assert_eq!(repo.files.len(), 1);
        assert!(!repo.created);
        assert!(!temp.path().join("fsmonitor-ran").exists());
        assert!(!temp.path().join("hook-ran").exists());
        Ok(())
    }

    #[test]
    fn hooks_wait_for_trust_before_a_commit() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("checkout");
        fs::create_dir(&dir)?;
        let path = dir.join("a.sql");
        fs::write(&path, "SELECT 1;")?;
        let nobody = HashSet::new();
        let repo = ready(Repo::run(dir.clone(), Operation::Init, &nobody)?);
        hook(&dir, "pre-commit", "hook-ran")?;

        let commit = Operation::Commit(path, "Save script".into());
        let Outcome::Review(review) = Repo::run(repo.root, commit, &nobody)? else {
            panic!("committed without asking");
        };
        assert!(review.findings.contains(&"hooks/pre-commit".to_string()));
        assert!(matches!(review.op, Operation::Commit(..)));
        assert!(!temp.path().join("hook-ran").exists());
        assert!(git(&dir, &["rev-parse", "--verify", "HEAD"]).is_err());
        Ok(())
    }

    #[test]
    fn looking_never_runs_a_nested_repository_filter() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path().join("checkout");
        let nested = dir.join("sub");
        fs::create_dir_all(&nested)?;
        setup(&dir, &["init"])?;
        setup(&nested, &["init"])?;
        fs::write(nested.join(".gitattributes"), "* filter=x\n")?;
        fs::write(nested.join("data.txt"), "hello\n")?;
        setup(&nested, &["add", "-A"])?;
        setup(&nested, &["commit", "-m", "nested"])?;
        fs::write(dir.join("a.sql"), "SELECT 1;")?;
        setup(&dir, &["add", "a.sql", "sub"])?;
        setup(&dir, &["commit", "-m", "top"])?;
        // Only the nested repository names a program. The review never sees it.
        let marker = sh_path(&temp.path().join("filter-ran"));
        let filter = format!("echo run > '{marker}'; cat");
        setup(&nested, &["config", "filter.x.clean", &filter])?;
        // A new timestamp makes Git compare the file's content again.
        fs::write(nested.join("data.txt"), "hello\n")?;

        let repo = ready(Repo::run(dir, Operation::Open, &HashSet::new())?);
        assert_eq!(repo.files.len(), 1);
        assert!(!temp.path().join("filter-ran").exists());
        Ok(())
    }

    #[test]
    fn pull_and_push_never_enter_a_submodule() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let base = temp.path();
        let (library, project) = (base.join("library"), base.join("project"));
        fs::create_dir_all(&library)?;
        fs::create_dir_all(&project)?;
        setup(&library, &["init"])?;
        fs::write(library.join("f.txt"), "one\n")?;
        setup(&library, &["add", "f.txt"])?;
        setup(&library, &["commit", "-m", "one"])?;
        setup(&project, &["init"])?;
        fs::write(project.join("a.sql"), "SELECT 1;")?;
        setup(&project, &["add", "a.sql"])?;
        setup(&project, &["submodule", "add", "../library", "sub"])?;
        setup(&project, &["commit", "-m", "top"])?;
        setup(base, &["clone", "--bare", "project", "origin.git"])?;
        setup(
            base,
            &["clone", "--recurse-submodules", "origin.git", "top"],
        )?;
        // Upstream moves the submodule to a commit the checkout lacks.
        fs::write(library.join("f.txt"), "two\n")?;
        setup(&library, &["commit", "-am", "two"])?;
        setup(
            base,
            &["clone", "--recurse-submodules", "origin.git", "work"],
        )?;
        setup(&base.join("work/sub"), &["pull", "origin", "main"])?;
        setup(&base.join("work"), &["commit", "-am", "bump"])?;
        setup(&base.join("work"), &["push", "origin", "HEAD:main"])?;
        // The submodule's own settings name a program for its transport.
        let top = base.join("top");
        let marker = sh_path(&base.join("submodule-ran"));
        let command = format!("echo run > '{marker}'; false");
        let sub = top.join("sub");
        setup(&sub, &["config", "core.sshCommand", &command])?;
        setup(
            &sub,
            &["config", "remote.origin.url", "ssh://example.invalid/x.git"],
        )?;
        // The user trusted what the review of the top repository showed.
        let trusted = HashSet::from([toplevel(&top)?]);

        ready(Repo::run(top.clone(), Operation::Pull, &trusted)?);
        assert!(!base.join("submodule-ran").exists());

        fs::write(sub.join("f.txt"), "local\n")?;
        setup(&sub, &["commit", "-am", "local"])?;
        setup(&top, &["commit", "-am", "local bump"])?;
        setup(&top, &["config", "push.recurseSubmodules", "on-demand"])?;
        ready(Repo::run(top, Operation::Push, &trusted)?);
        assert!(!base.join("submodule-ran").exists());
        Ok(())
    }

    #[test]
    fn a_push_to_a_folder_on_this_computer_waits_for_review() -> Result<()> {
        // remote.origin.url, then the legacy remotes file that Git still reads.
        for legacy in [false, true] {
            let temp = tempfile::tempdir()?;
            let dir = archive(temp.path())?;
            receiver(&dir, "vendor/r.git", &temp.path().join("hook-ran"))?;
            if legacy {
                fs::create_dir_all(dir.join(".git/remotes"))?;
                fs::write(
                    dir.join(".git/remotes/origin"),
                    "URL: ./vendor/r.git\nPush: HEAD\n",
                )?;
            } else {
                setup(&dir, &["remote", "add", "origin", "./vendor/r.git"])?;
            }
            let Outcome::Review(review) = Repo::run(dir, Operation::Push, &HashSet::new())? else {
                panic!("pushed without asking (legacy: {legacy})");
            };
            assert!(
                review
                    .findings
                    .contains(&"remote origin (local)".to_string()),
                "{:?}",
                review.findings
            );
            assert!(!temp.path().join("hook-ran").exists());
        }
        Ok(())
    }

    #[test]
    fn push_needs_a_remote_named_origin() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = archive(temp.path())?;
        // Without that remote, Git reads "origin" as a folder in the checkout.
        receiver(&dir, "origin", &temp.path().join("hook-ran"))?;
        assert!(Repo::run(dir, Operation::Push, &HashSet::new()).is_err());
        assert!(!temp.path().join("hook-ran").exists());
        Ok(())
    }

    #[test]
    fn pull_and_push_show_where_they_go_without_credentials() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = archive(temp.path())?;
        let url = "https://user:secret@example.com/org/repo.git";
        setup(&dir, &["remote", "add", "origin", url])?;
        let push = "git@example.org:team/repo.git";
        setup(&dir, &["remote", "set-url", "--push", "origin", push])?;
        // A push goes to every push URL, so the dialog must name each one.
        let mirror = "https://token@mirror.example.net/x.git";
        setup(
            &dir,
            &["remote", "set-url", "--add", "--push", "origin", mirror],
        )?;
        let repo = ready(Repo::run(dir, Operation::Open, &HashSet::new())?);
        assert_eq!(repo.pull_from, "example.com/org/repo.git");
        assert_eq!(
            repo.push_to,
            ["example.org:team/repo.git", "mirror.example.net/x.git"]
        );
        Ok(())
    }

    #[test]
    fn only_urls_another_machine_serves_skip_the_review() {
        for url in [
            "https://example.com/org/repo.git",
            "http://example.com/r.git",
            "ssh://git@example.com/org/r.git",
            "git://example.com/r.git",
            "git@github.com:org/repo.git",
            "example.com:repo.git",
        ] {
            assert!(remote_url(url), "{url}");
        }
        for url in [
            "./vendor/r.git",
            "../remote.git",
            "/srv/r.git",
            "C:\\repos\\r.git",
            "C:/repos/r.git",
            "file:///tmp/r.git",
            "\\\\server\\share\\r.git",
            "ext::sh -c x",
            "fd::0",
            "origin",
            "-oProxyCommand=x:y",
            "ssh://-oProxyCommand=x/r",
            "https://",
            "",
        ] {
            assert!(!remote_url(url), "{url}");
        }
    }

    #[test]
    fn a_maintenance_command_waits_for_trust_before_a_commit() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = archive(temp.path())?;
        let marker = sh_path(&temp.path().join("gc-ran"));
        let command = format!("echo run > '{marker}'");
        // Git runs maintenance after a commit. These settings make it prune now.
        for (key, value) in [
            ("gc.auto", "1"),
            ("gc.autodetach", "false"),
            ("gc.pruneexpire", "now"),
            ("gc.recentObjectsHook", command.as_str()),
        ] {
            setup(&dir, &["config", key, value])?;
        }
        let path = dir.join("a.sql");
        fs::write(&path, "SELECT 2;")?;

        let commit = Operation::Commit(path, "Save script".into());
        let Outcome::Review(review) = Repo::run(dir, commit, &HashSet::new())? else {
            panic!("committed without asking");
        };
        assert!(
            review
                .findings
                .contains(&"gc.recentobjectshook".to_string())
        );
        assert!(!temp.path().join("gc-ran").exists());
        Ok(())
    }

    #[test]
    fn looking_at_a_partial_clone_fetches_nothing() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let base = temp.path();
        let source = base.join("source");
        fs::create_dir_all(source.join("dir"))?;
        setup(&source, &["init"])?;
        fs::write(source.join("dir/a.sql"), "SELECT 1;")?;
        setup(&source, &["add", "-A"])?;
        setup(&source, &["commit", "-m", "one"])?;
        setup(&source, &["config", "uploadpack.allowFilter", "true"])?;
        let url = format!("file://{}", sh_path(&source));
        setup(
            base,
            &["clone", "--filter=tree:0", "--no-checkout", &url, "top"],
        )?;
        let top = base.join("top");
        let packs = || -> Result<usize> {
            Ok(fs::read_dir(top.join(".git/objects/pack"))?
                .flatten()
                .filter(|entry| entry.path().extension().is_some_and(|e| e == "pack"))
                .count())
        };
        let before = packs()?;

        let Outcome::Review(review) = Repo::run(top.clone(), Operation::Open, &HashSet::new())?
        else {
            panic!("opened a partial clone without asking");
        };
        for key in ["remote.origin.promisor", "remote.origin.partialclonefilter"] {
            assert!(review.findings.contains(&key.to_string()), "{key}");
        }
        // Trusted, it may fail to list files it lacks. It still contacts nobody.
        let trusted = HashSet::from([toplevel(&top)?]);
        let _ = Repo::run(top.clone(), Operation::Open, &trusted);
        assert_eq!(packs()?, before);
        Ok(())
    }

    #[test]
    fn review_summary_fits_one_line_and_counts_the_rest() {
        let summary = |items: &[&str]| {
            Review {
                dir: PathBuf::new(),
                root: PathBuf::new(),
                findings: items.iter().map(|item| item.to_string()).collect(),
                op: Operation::Open,
            }
            .summary()
        };
        assert_eq!(summary(&["core.fsmonitor"]), "core.fsmonitor");
        assert_eq!(
            summary(&["core.fsmonitor", "hooks/pre-commit"]),
            "core.fsmonitor · hooks/pre-commit"
        );
        assert_eq!(
            summary(&[
                "core.fsmonitor",
                "core.sshcommand",
                "credential.helper",
                "hooks/pre-commit",
                "hooks/pre-push",
            ]),
            "core.fsmonitor · core.sshcommand · +3"
        );
    }

    #[test]
    fn only_descriptive_settings_skip_the_review() {
        for key in [
            "core.repositoryformatversion",
            "core.filemode",
            "core.bare",
            "core.logallrefupdates",
            "core.symlinks",
            "core.ignorecase",
            "core.worktree",
            "remote.origin.url",
            "remote.origin.fetch",
            "branch.main.remote",
            "branch.feature/Login.v2.merge",
            "user.email",
            "extensions.objectformat",
            "submodule.lib/parser.url",
            "lfs.repositoryformatversion",
            "lfs.https://example.com/org/repo.git/info/lfs.access",
            "gc.auto",
            "gc.pruneexpire",
            "gc.refs/remotes/*.reflogexpire",
            "maintenance.strategy",
            "maintenance.gc.enabled",
            "maintenance.loose-objects.batchsize",
            "pack.threads",
            "color.status.added",
        ] {
            assert!(plain(key), "{key}");
        }
        for key in [
            "core.fsmonitor",
            "core.sshcommand",
            "core.hookspath",
            "core.askpass",
            "core.gitproxy",
            "core.editor",
            "credential.helper",
            "credential.https://example.com.helper",
            "filter.pack.clean",
            "diff.external",
            "diff.pack.textconv",
            "merge.pack.driver",
            "url.https://elsewhere.example/.insteadof",
            "remote.origin.uploadpack",
            "remote.origin.receivepack",
            "remote.origin.vcs",
            "protocol.ext.allow",
            "include.path",
            "includeif.gitdir:/work/.path",
            "extensions.worktreeconfig",
            "submodule.lib.update",
            "gpg.program",
            "gpg.ssh.program",
            "http.proxy",
            "http.sslverify",
            "alias.status",
            "pager.status",
            "lfs.customtransfer.agent.path",
            "core.remote.url",
            "core",
            "",
            // Background maintenance after a commit runs this command.
            "gc.recentobjectshook",
            "gc.refs/remotes/*.recentobjectshook",
            "maintenance.repo",
            // Off, a checkout can write into .git through a short-name alias.
            "core.protectntfs",
            "core.protecthfs",
            // A missing object makes Git fetch it from this remote.
            "extensions.partialclone",
            "remote.origin.promisor",
            "remote.origin.partialclonefilter",
        ] {
            assert!(!plain(key), "{key}");
        }
    }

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
        let repo = ready(Repo::run(dir.clone(), Operation::Init, &HashSet::new())?);
        // The app trusts what it creates, including hooks from the developer's own template.
        let trusted = HashSet::from([repo.root.clone()]);
        git(&dir, &["remote", "add", "origin", "../remote.git"])?;
        fs::write(dir.join("also.sql"), "SELECT 2;")?;
        git(&dir, &["add", "also.sql"])?;
        let path = dir.join("example 1.sql");
        fs::write(&path, "SELECT 1;")?;
        ready(Repo::run(
            dir.clone(),
            Operation::Commit(path, "Save sample script".into()),
            &trusted,
        )?);
        assert_eq!(
            git(&dir, &["ls-tree", "--name-only", "HEAD"])?.trim(),
            "example 1.sql"
        );
        assert_eq!(
            git(&dir, &["diff", "--cached", "--name-only"])?.trim(),
            "also.sql"
        );
        ready(Repo::run(dir.clone(), Operation::Push, &trusted)?);
        ready(Repo::run(dir.clone(), Operation::Pull, &trusted)?);
        let remote = git(
            temp.path(),
            &["--git-dir=remote.git", "rev-parse", &repo.branch],
        )?;
        assert_eq!(git(&dir, &["rev-parse", "HEAD"])?, remote);
        Ok(())
    }

    #[test]
    fn opens_only_sql_files_in_a_disposable_repository() -> Result<()> {
        let temp = tempfile::tempdir()?;
        fs::write(temp.path().join("a b.sql"), "SELECT 1;")?;
        fs::write(temp.path().join("notes.txt"), "unrelated")?;
        let repo = ready(Repo::run(
            temp.path().to_owned(),
            Operation::Init,
            &HashSet::new(),
        )?);
        assert_eq!(repo.files, vec![("a b.sql".to_string(), "??".to_string())]);
        assert_eq!(repo.read(0)?.1, "SELECT 1;");
        Ok(())
    }
}
