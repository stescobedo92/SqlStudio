---
title: Build from source
description: Build SQL Studio from source on Windows, macOS and Linux. Prerequisites per platform, the toolchain pinned by rust-toolchain.toml, cargo commands, how build.rs publishes the .NET driver, and how to assemble a package like the release workflow.
---

# Build from source

SQL Studio builds with Cargo. A build script publishes the .NET driver next to the Rust binary, so one `cargo build` gives you a complete, runnable app.

## Prerequisites

### Every platform

| Tool | Why |
| --- | --- |
| [rustup](https://rustup.rs/) | Installs the exact Rust compiler that `rust-toolchain.toml` pins, with `rustfmt` and `clippy`. |
| [Git](https://git-scm.com/) | Clones the repository and the pinned WarpUI revision. |
| A native C/C++ toolchain | Builds native dependencies of WarpUI. |
| [.NET 10 SDK](https://dotnet.microsoft.com/download/dotnet/10.0) or newer | `build.rs` runs `dotnet publish` for the driver. The SDK includes the runtime that the app needs to start the driver. |

The toolchain file pins one compiler for local builds, CI and released packages:

```toml
[toolchain]
channel = "1.99.1"
profile = "minimal"
components = ["rustfmt", "clippy"]
```

Run `rustup toolchain install` in the repository folder to install that version, as the release workflow does. Dependabot proposes each new version as a reviewed change.

### Windows

- Visual Studio C++ Build Tools, with the Windows SDK.
- libclang.

The release workflow builds on `windows-2025` runners.

### macOS

- Xcode with the Metal tools. If `xcrun -sdk macosx metal --version` fails, download the Metal toolchain with `xcodebuild -downloadComponent MetalToolchain`, as the workflow does.
- Set the deployment target to macOS 14:

  ```sh
  export MACOSX_DEPLOYMENT_TARGET=14.0
  ```

The workflow builds on `macos-15` (Apple silicon) and `macos-15-intel` runners.

### Linux

The release workflow targets Ubuntu 24.04 and installs these packages:

```sh
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  clang libclang-dev pkgconf libfontconfig-dev libfreetype-dev \
  libx11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libwayland-dev libxkbcommon-dev libssl-dev libdbus-1-dev \
  fonts-dejavu-core desktop-file-utils
```

`fonts-dejavu-core` gives the app a monospace font at run time, and `desktop-file-utils` is only needed to validate the `.desktop` file when you assemble a package.

## Clone and build

```sh
git clone https://github.com/stescobedo92/SqlStudio.git
cd SqlStudio
cargo run --locked
```

`cargo run` builds a debug binary and starts it. The commands the project uses:

| Command | Purpose |
| --- | --- |
| `cargo run --locked` | Build and start a debug build |
| `cargo build --release --locked` | Build an optimized binary in `target/release` |
| `cargo fmt --check` | Check formatting, as CI does |
| `cargo clippy --locked --all-targets -- -D warnings` | Lint, treating warnings as errors |
| `cargo test --locked --all-targets` | Unit tests and the driver checks. See [Testing](/develop/testing). |

`--locked` makes Cargo use exactly the versions in `Cargo.lock` and fail instead of updating it.

After `cargo build --release --locked`, the app is:

```text
target/release/
├── sql-studio            (sql-studio.exe on Windows)
└── driver/
    ├── SqlBridge.dll
    ├── SqlBridge.runtimeconfig.json
    └── … the driver's dependencies
```

Keep `driver` beside the executable when you copy the build elsewhere.

## How build.rs publishes the driver

[`build.rs`](https://github.com/stescobedo92/SqlStudio/blob/master/build.rs) runs before the Rust code compiles:

1. **On Windows**, it embeds `assets/app/sql-studio.ico` as resource 257, the icon WarpUI loads for the window and the taskbar, with the product name **SQL Studio**.
2. It hashes the driver's inputs: every `.cs` file of the driver, `SqlBridge.csproj` and `packages.lock.json`. Cargo reruns the script when any of them changes.
3. It finds the profile folder, such as `target/debug` or `target/release`, and compares the hash with `driver/.inputs` in it. If the hash matches and `SqlBridge.dll` and `SqlBridge.runtimeconfig.json` exist, it stops: the driver is up to date.
4. Otherwise it runs:

   ```sh
   dotnet publish driver/SqlBridge.csproj -c Release -p:RestoreLockedMode=true --nologo -o target/<profile>/driver
   ```

   and writes the new hash to `driver/.inputs`.
5. It exports the driver folder to the tests as `SQL_STUDIO_TEST_DRIVER`, so `cargo test` uses the driver it just published.

The driver targets `net10.0` with `RollForward` set to `Major`, so a newer major .NET runtime also runs it. `RestoreLockedMode=true` makes the restore fail rather than drift from [`driver/packages.lock.json`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/packages.lock.json), and [`driver/nuget.config`](https://github.com/stescobedo92/SqlStudio/blob/master/driver/nuget.config) restores from nuget.org only.

::: warning Windows locks the driver while it runs
While SQL Studio has open sessions, Windows keeps `SqlBridge.dll` locked, and `dotnet publish` cannot replace it. Close running SQL Studio windows before you rebuild after changing driver files.
:::

::: info If dotnet is missing
The build script stops with a message asking you to install the .NET 10 SDK or later to build the SQL driver. Install it and build again.
:::

## Check a build without a display

The client has a packaging self-check that needs no window, credentials or server:

```sh
target/release/sql-studio --check-package
```

It runs the driver's offline checks (`--check-auth`), opens the SQLite sample through the real client-to-driver path and checks that `SELECT COUNT(*) FROM main.Sales;` returns `60`. The release workflow runs it on every package.

## Assemble a package like the release workflow

[`.github/scripts/release.py`](https://github.com/stescobedo92/SqlStudio/blob/master/.github/scripts/release.py) builds the same archives as CI, on the matching host only:

```sh
cargo build --release --locked
python .github/scripts/release.py package windows-x64   # or linux-x64, macos-arm64, macos-x64
```

| Target | What the script does | Output in `target/dist` |
| --- | --- | --- |
| `windows-x64` | Copies the executable, the `driver` folder without `.pdb` files, the README, the screenshots and the licenses; runs `--check-package`; zips the folder and checks the archive | `sql-studio-v<version>-windows-x64.zip` |
| `linux-x64` | The same, plus `share/applications/com.stescobedo92.sqlstudio.desktop` and a 512 px icon, validated with `desktop-file-validate`; checks the executable bit | `sql-studio-v<version>-linux-x64.tar.gz` |
| `macos-arm64`, `macos-x64` | Builds `SQL Studio.app` with a self-contained driver for the architecture, signs it ad hoc (the driver host with the JIT entitlement), creates a DMG, mounts it, copies the app out, verifies the signatures and runs `--check-package` with a clean environment | `sql-studio-v<version>-macos-<arch>.dmg` |

The script reads the version from `Cargo.toml` with `cargo metadata`. `CARGO_TARGET_DIR` is respected.

## Refresh the application icon

The source is [`assets/app/sql-studio.svg`](https://github.com/stescobedo92/SqlStudio/blob/master/assets/app/sql-studio.svg). After changing it:

```sh
npx --package=@tauri-apps/cli@2.13.1 tauri icon assets/app/sql-studio.svg --output target/sql-studio-icons
```

Copy `icon.png`, `icon.ico` and `icon.icns` to `assets/app/` with the base name `sql-studio`. Regular builds use these files directly.

## Common problems

| Symptom | Fix |
| --- | --- |
| The build fails in a native dependency on Windows | Install the C++ Build Tools, the Windows SDK and libclang, and build from a developer shell. |
| Metal shader compilation fails on macOS | Install Xcode with the Metal tools, or run `xcodebuild -downloadComponent MetalToolchain`. |
| `dotnet publish` fails with a locked file on Windows | Close SQL Studio, then build again. |
| `RestoreLockedMode` errors | A NuGet package changed without its lock file. Restore with the lock file from the repository, or update both together. |
| The app starts but cannot open a connection | The `driver` folder is missing next to the executable, or the .NET runtime cannot start. Run `--check-package` to see the error. |
