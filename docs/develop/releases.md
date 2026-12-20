---
title: Releases
description: How SQL Studio is built, tested and published. The CI on pull requests and master, SemVer tags that must match Cargo.toml, release notes from docs/releases, the pinned toolchain, uncached tag builds, the cargo-deny gate, provenance attestations, SHA256SUMS and how to verify a download.
---

# Releases

One GitHub Actions workflow, [`.github/workflows/release.yml`](https://github.com/stescobedo92/SqlStudio/blob/master/.github/workflows/release.yml), builds and tests SQL Studio on every change and publishes a release when a version tag is pushed. A helper script, [`.github/scripts/release.py`](https://github.com/stescobedo92/SqlStudio/blob/master/.github/scripts/release.py), checks the version and assembles each package on its own platform.

## When the workflow runs

| Event | What happens |
| --- | --- |
| A pull request | Version check, formatting, advisories, and a build and test of all four packages |
| A push to `master` | The same |
| A push of a tag starting with `v` | The same, then **publish** after every job passed |
| Manual run (`workflow_dispatch`) | The same as a push to `master` |

Runs of the same branch cancel each other, except tag runs, which always finish. The workflow has read-only access to the repository by default, and every third-party action is pinned to a full commit SHA.

## Jobs

```text
version ──────────► build × 4 ──┐
(SemVer tag check,              │
 cargo fmt --check)             ├──► publish (tags only)
                                │
advisories ─────────────────────┘
(cargo deny)
```

### version

1. Installs the Rust toolchain pinned in [`rust-toolchain.toml`](https://github.com/stescobedo92/SqlStudio/blob/master/rust-toolchain.toml) with `rustup toolchain install --no-self-update`.
2. Runs `python3 .github/scripts/release.py version`, which reads the package version with `cargo metadata --locked`, so Cargo itself parses the SemVer, pre-release identifiers included. On a tag build, the tag must be exactly `v` followed by that version, or the job fails with **Expected the Git tag v… for this Cargo.toml**.
3. Runs `cargo fmt --check`.

### advisories

Runs `cargo deny check advisories --all-features --locked` with the rules in [`deny.toml`](https://github.com/stescobedo92/SqlStudio/blob/master/deny.toml):

| Advisory | Effect |
| --- | --- |
| A known vulnerability in any Rust dependency | Always fails |
| Unmaintained or unsound | Fails for direct dependencies only; the others arrive through WarpUI |
| `RUSTSEC-2026-0543` | Ignored: `chrono` is unmaintained, has no reported vulnerability and only formats the chat history time |

Publishing needs this job to pass, so a release never ships with a known vulnerability in a Rust dependency.

### build

A matrix of four native builds, each on its own runner with a 50-minute limit:

| Target | Runner | Package |
| --- | --- | --- |
| `linux-x64` | `ubuntu-24.04` | `sql-studio-v<version>-linux-x64.tar.gz` |
| `windows-x64` | `windows-2025` | `sql-studio-v<version>-windows-x64.zip` |
| `macos-arm64` | `macos-15` | `sql-studio-v<version>-macos-arm64.dmg` |
| `macos-x64` | `macos-15-intel` | `sql-studio-v<version>-macos-x64.dmg` |

Each build:

1. Installs the .NET 10 SDK, the Linux development libraries or the Apple Metal compiler, and the pinned Rust toolchain.
2. Restores a cache of the Cargo registry, Git dependencies, NuGet packages and `target/release`, keyed by target, compiler version and lock files, **except on tag builds**. A released package is compiled from the tagged sources alone: no earlier build supplies its objects, crates or NuGet packages.
3. Runs `cargo build --release --locked` and `cargo test --release --locked --all-targets`.
4. Assembles and verifies the package with `release.py package <target>`. Every package runs `sql-studio --check-package`, which checks the authentication providers and runs a sample query through the bundled driver. On each Mac runner, the script also mounts the DMG, copies the app out as a user would, ejects the image, verifies the signatures with `codesign --strict` and runs the check with a clean environment, without the runner's `dotnet`.
5. Uploads the package as a workflow artifact, kept for five days.

### publish

Runs only for a pushed tag starting with `v`, after `version`, `advisories` and every `build` succeeded. It is the only job with write permissions: `contents: write` to create the release, and `id-token: write` with `attestations: write` to sign provenance.

1. Downloads the four packages.
2. Attests the build provenance of each package with GitHub's `attest-build-provenance` action.
3. Checks that all four files exist and are not empty, writes `SHA256SUMS` with `sha256sum` and verifies it.
4. Creates the GitHub release `SQL Studio <tag>` from the tag (`--verify-tag`), with the four packages and `SHA256SUMS`.

| Release detail | Rule |
| --- | --- |
| Pre-release | A version with a pre-release identifier, such as `v0.7.0-beta.1`, becomes a GitHub prerelease. Build metadata after `+` is ignored for this check. |
| Release notes | `docs/releases/<tag>.md` when it exists, such as `docs/releases/v0.6.2.md`. Otherwise GitHub generates notes. |

## Make a release

1. Set the new version in `Cargo.toml` and let Cargo update `Cargo.lock`. Both must agree, because the workflow builds with `--locked`.
2. Write the notes in `docs/releases/v<version>.md`. Existing files in [`docs/releases`](https://github.com/stescobedo92/SqlStudio/tree/master/docs/releases) show the style. See also the site's [Changelog](/changelog).
3. Merge to `master` and wait for the workflow to pass.
4. Tag the merge commit with `v<version>` and push the tag.

The publish job then creates the release. A tag that does not match `Cargo.toml` stops the run before anything is built.

## Pinned toolchain and dependencies

| What | Pinned by |
| --- | --- |
| Rust compiler | `rust-toolchain.toml` (currently `1.99.1`), for local builds, CI and packages |
| Rust crates | `Cargo.lock`, used with `--locked` everywhere |
| WarpUI | A Git revision in `Cargo.toml` |
| NuGet packages | `driver/packages.lock.json`, restored in locked mode from nuget.org only |
| GitHub Actions | Full commit SHAs in the workflow |

[Dependabot](https://github.com/stescobedo92/SqlStudio/blob/master/.github/dependabot.yml) proposes weekly updates for crates, the Rust toolchain, the driver's NuGet packages, the workflow actions and the documentation site's npm packages, so every upgrade is a reviewed pull request.

## Verify a download

Every release lists `SHA256SUMS` next to the packages. Releases after v0.6.1 also carry a build provenance attestation.

**1. Check the SHA-256 digest.** Compute the digest of the file you downloaded and compare it with its line in `SHA256SUMS`:

::: code-group

```sh [Linux]
sha256sum sql-studio-v0.6.2-linux-x64.tar.gz
```

```sh [macOS]
shasum -a 256 ~/Downloads/sql-studio-v0.6.2-macos-arm64.dmg
```

```powershell [Windows]
Get-FileHash .\sql-studio-v0.6.2-windows-x64.zip -Algorithm SHA256
```

:::

On Linux, you can also download `SHA256SUMS` into the same folder and let `sha256sum` compare for you:

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

**2. Verify the provenance attestation.** With the [GitHub CLI](https://cli.github.com/):

```sh
gh attestation verify sql-studio-v0.6.2-windows-x64.zip --repo stescobedo92/SqlStudio
```

A successful verification confirms that this repository's release workflow built the file, and from which commit. A matching digest confirms that the file is the one published.

::: warning Signatures
Windows packages do not carry a publisher signature. macOS packages have an ad hoc signature, without an Apple Developer ID or notarization, so Gatekeeper may still warn on first launch. See [FAQ](/reference/faq#macos-says-apple-could-not-verify-sql-studio).
:::

## Documentation site

A separate workflow builds this site with VitePress and deploys it to GitHub Pages on pushes to `master` that change `docs/`. See [Testing](/develop/testing#run-the-documentation-site-locally).
