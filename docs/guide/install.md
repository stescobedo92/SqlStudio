---
title: Install SQL Studio
description: Download, verify and install SQL Studio on Windows, macOS and Linux, then update or remove it.
---

# Install SQL Studio

SQL Studio ships as a ZIP for Windows, a disk image for each Mac architecture and a tar.gz for Linux. This page shows how to choose the right package, check that it is the file the project published, install it and later update or remove it.

**What you'll learn**

- Which package and runtime each system needs.
- How to verify a download with `SHA256SUMS` and with a build provenance attestation.
- How to install, update and uninstall on each platform.

## Requirements

| System | Package suffix | Runtime |
| --- | --- | --- |
| Windows x64 | `windows-x64.zip` | [.NET 10 runtime](https://dotnet.microsoft.com/download/dotnet/10.0) or a newer major version |
| macOS 14 or later, Apple silicon | `macos-arm64.dmg` | Included in the disk image |
| macOS 14 or later, Intel | `macos-x64.dmg` | Included in the disk image |
| Linux x64 (built for Ubuntu 24.04) | `linux-x64.tar.gz` | .NET 10 runtime or newer, fontconfig and a monospace font such as DejaVu Sans Mono |

To check which .NET runtimes are installed on Windows or Linux, run:

```sh
dotnet --list-runtimes
```

Look for a line that starts with `Microsoft.NETCore.App 10.` or a higher major version.

## Download

Open the [latest release](https://github.com/stescobedo92/SqlStudio/releases/latest) on GitHub. Each release has four packages and a checksum file. The names follow this pattern, where `v0.7.0` is the release tag:

| File | For |
| --- | --- |
| `sql-studio-v0.7.0-windows-x64.zip` | Windows x64 |
| `sql-studio-v0.7.0-macos-arm64.dmg` | Macs with an Apple chip |
| `sql-studio-v0.7.0-macos-x64.dmg` | Macs with an Intel processor |
| `sql-studio-v0.7.0-linux-x64.tar.gz` | Linux x64 |
| `SHA256SUMS` | SHA-256 digests of the four packages |

::: tip Which Mac do I have?
Open **Apple menu → About This Mac**. An Apple chip (M1, M2 and later) needs `macos-arm64.dmg`. An Intel processor needs `macos-x64.dmg`.
:::

## Verify the download

Verification takes a minute and confirms that nobody changed the file on its way to you.

### Compare the SHA-256 digest

Download `SHA256SUMS` from the same release and compare the digest of your file with the line that names it.

::: code-group

```powershell [Windows]
Get-FileHash .\sql-studio-v0.7.0-windows-x64.zip -Algorithm SHA256
```

```sh [macOS]
shasum -a 256 ~/Downloads/sql-studio-v*-macos-*.dmg
```

```sh [Linux]
sha256sum --check --ignore-missing SHA256SUMS
```

:::

On Windows and macOS, compare the printed digest with the matching line in `SHA256SUMS`. On Linux, run the command in the folder that holds both files. It prints `OK` next to each package it finds.

### Check the build provenance attestation

Releases after v0.6.1 also carry a build provenance attestation. It proves that this repository's release workflow built the file. With the [GitHub CLI](https://cli.github.com/) installed and signed in, run:

```sh
gh attestation verify sql-studio-v0.7.0-linux-x64.tar.gz --repo stescobedo92/SqlStudio
```

Replace the file name with the package you downloaded. The command fails if the file was not built by this repository's workflow. Release packages are compiled from the tagged sources without a build cache, and a known advisory in a Rust dependency stops a release.

::: warning
Stop if a digest differs or the attestation check fails. Download the package again from the release page instead of opening it.
:::

## Install on Windows

1. Install the [.NET 10 runtime](https://dotnet.microsoft.com/download/dotnet/10.0) if `dotnet --list-runtimes` does not list it.
2. Right-click the ZIP and choose **Extract All**. Extract the **whole** archive to a folder you keep, for example under your user profile.
3. Open the extracted folder `sql-studio-v0.7.0-windows-x64` and run `sql-studio.exe`.

The folder contains `sql-studio.exe`, the `driver` folder and the README with its images. SQL Studio starts the driver with the `dotnet` command, so the runtime must be on your `PATH`.

::: warning Keep the driver folder
Always keep the `driver` folder beside `sql-studio.exe`. Running the executable from inside the ZIP, or copying it alone to another folder, leaves the app without its database driver.
:::

The Windows executable has no publisher signature. Windows may warn you before the first launch. Check the digest first, and only continue for a file you verified.

## Install on macOS

1. Open the disk image you downloaded.
2. Drag **SQL Studio** to **Applications**.
3. Eject the disk image.
4. Open **SQL Studio** from **Applications**.

The Mac packages include the database driver and .NET, so you install nothing else.

### First launch and Open Anyway

SQL Studio uses an ad hoc signature and has no Apple Developer ID signature or notarization. Gatekeeper may say that Apple could not verify the app, even when the digest matches.

If you trust the source and the digest matches:

1. Try to open the installed copy in **Applications**.
2. When the verification alert appears, dismiss it.
3. Immediately open **System Settings → Privacy & Security** and look in the **Security** section for SQL Studio. Choose **Open**, then **Open Anyway**. Some macOS versions show **Open Anyway** directly.

Apple documents [this exception](https://support.apple.com/guide/mac-help/mh40616/mac) and the roughly one-hour window after a launch attempt during which the button stays available.

::: danger
Stop if the digest differs, macOS reports that the app is damaged, or it says the app will harm your computer. Apple describes the [different alerts and restrictions](https://support.apple.com/en-us/102445). On a managed Mac where the button is missing after a fresh attempt, ask your administrator whether exceptions are allowed.
:::

## Install on Linux

The Linux build targets Ubuntu 24.04 and needs a graphical desktop session.

1. Install the .NET 10 runtime or a newer major version, fontconfig and a monospace font such as DejaVu Sans Mono. On Ubuntu, the font packages are:

   ```sh
   sudo apt install fontconfig fonts-dejavu-core
   ```

   Follow [Microsoft's instructions](https://dotnet.microsoft.com/download/dotnet/10.0) to install the .NET runtime for your distribution.

2. Extract the full archive in a folder you keep:

   ```sh
   tar -xzf sql-studio-v0.7.0-linux-x64.tar.gz
   cd sql-studio-v0.7.0-linux-x64
   ```

3. Start SQL Studio from a graphical desktop:

   ```sh
   ./sql-studio
   ```

SQL passwords that you ask SQL Studio to remember go to a Secret Service provider, such as GNOME Keyring.

### Add SQL Studio to the application menu

The archive includes a desktop entry and a 512-pixel icon. To show SQL Studio in your application menu and associate its icon with X11 and Wayland windows, keep the extracted folder in a permanent location. Then run these commands from inside it, with `~/.local/bin` on your desktop session's `PATH`:

```sh
data="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$HOME/.local/bin"
ln -s "$PWD/sql-studio" "$HOME/.local/bin/sql-studio"
install -Dm644 share/applications/*.desktop -t "$data/applications"
install -Dm644 share/icons/hicolor/512x512/apps/*.png -t "$data/icons/hicolor/512x512/apps"
```

| Command | What it does |
| --- | --- |
| `ln -s …` | Puts a `sql-studio` link in `~/.local/bin`, which the desktop entry starts. |
| `install … applications` | Copies `com.stescobedo92.sqlstudio.desktop` to your applications folder. |
| `install … apps` | Copies the icon `com.stescobedo92.sqlstudio.png` to your icon theme. |

If you move the extracted folder, update the symbolic link to its new location.

## First start

At the first start SQL Studio opens with English and the light theme. Object Explorer lists **Local sample (SQLite)**, and its sales query runs on its own so that you see results at once. Continue with [Your first query](/guide/first-query).

To switch to Spanish or the dark theme, open **View** and choose **Español** or **Dark theme**. Both choices persist across launches.

## Update SQL Studio

SQL Studio does not check for updates. Watch the [Releases page](https://github.com/stescobedo92/SqlStudio/releases) and install a new version like this:

1. Quit SQL Studio. If a transaction is open, it asks whether to roll it back first.
2. Download and [verify](#verify-the-download) the new package.
3. Install it:
   - **Windows:** extract the new ZIP to a new folder and run its `sql-studio.exe`. Delete the old folder afterwards. Don't copy new files over an old folder, so that the `driver` folder only holds files from one version.
   - **macOS:** drag the new **SQL Studio** to **Applications** and choose to replace the old copy.
   - **Linux:** extract the new archive and point the link at it, from inside the new folder: `ln -sf "$PWD/sql-studio" "$HOME/.local/bin/sql-studio"`.

Your settings, saved connections, saved passwords and histories live outside the application folder, so an update keeps them.

## Uninstall SQL Studio

1. **Optional:** in SQL Studio, right-click each saved SQL Server connection and choose **Delete connection…**. This also removes its saved password from the credential store.
2. Quit SQL Studio.
3. Remove the application:
   - **Windows:** delete the extracted folder.
   - **macOS:** move **SQL Studio** from **Applications** to the Trash.
   - **Linux:** delete the extracted folder, the link and the desktop files:

     ```sh
     data="${XDG_DATA_HOME:-$HOME/.local/share}"
     rm "$HOME/.local/bin/sql-studio"
     rm "$data/applications/com.stescobedo92.sqlstudio.desktop"
     rm "$data/icons/hicolor/512x512/apps/com.stescobedo92.sqlstudio.png"
     ```

4. **Optional:** remove your data. SQL Studio keeps these folders per user:

| System | Settings (`settings.json`) | Saved connections (`connections.json`) | Histories (`query-history-v1.bin`, `chat-history-v1.bin`) |
| --- | --- | --- | --- |
| Windows | `%APPDATA%\stescobedo92\SqlStudio\config` | `%LOCALAPPDATA%\stescobedo92\SqlStudio\config` | `%LOCALAPPDATA%\stescobedo92\SqlStudio\data` |
| macOS | `~/Library/Application Support/com.stescobedo92.SqlStudio` | same folder | same folder |
| Linux | `~/.config/sqlstudio` | `~/.config/sqlstudio` | `~/.local/share/sqlstudio` |

On Linux, `$XDG_CONFIG_HOME` and `$XDG_DATA_HOME` replace `~/.config` and `~/.local/share` when they are set.

The operating system's credential store (Windows Credential Manager, macOS Keychain or a Linux Secret Service provider) holds entries under the service name `com.stescobedo92.sqlstudio`: saved SQL passwords and the keys `query-history-v1` and `chat-history-v1` that encrypt the histories. Delete them with your system's credential manager if you no longer need them.

::: warning
Deleting a history key makes the matching history file unreadable. Delete the key and its file together.
:::

## Troubleshooting

| Message or symptom | What to do |
| --- | --- |
| **Could not start .NET 10 or later** | Install the .NET 10 runtime or newer and make sure `dotnet` runs from a terminal. |
| **Missing database driver at** followed by a path | Extract the complete archive and keep the `driver` folder beside the executable. |
| **The driver stopped. Check your .NET installation.** | Repair or reinstall the .NET runtime, then start SQL Studio again. |
| **Missing bundled database driver. Reinstall SQL Studio.** (macOS) | Replace the app in **Applications** with a fresh copy from the disk image. |
| Nothing appears on Linux | Start `./sql-studio` from a terminal inside a graphical session, and install fontconfig and a monospace font. |
| macOS refuses to open the app | Follow [First launch and Open Anyway](#first-launch-and-open-anyway). |

## Next steps

- [Run your first query](/guide/first-query) on the local sample.
- [Connect to SQL Server](/connect/).
- Read the [changelog](/changelog) to see what each release added.
