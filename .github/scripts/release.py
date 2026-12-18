"""Validate the Cargo version and assemble native archives on their target hosts."""

import json
import os
import platform
import plistlib
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

APP_ID = "com.stescobedo92.sqlstudio"
ICON = Path("assets/app/sql-studio.png")


def version():
    # Let Cargo parse SemVer, including identifiers in pre-release versions.
    manifest = subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"]
    )
    package = json.loads(manifest)["packages"][0]
    value = package["version"]
    tag = "v" + value
    if os.environ.get("GITHUB_REF_TYPE") == "tag" and os.environ["GITHUB_REF_NAME"] != tag:
        raise SystemExit(f"Expected the Git tag {tag} for this Cargo.toml")
    return value


def package(target, value):
    system = {"Windows": "windows", "Darwin": "macos", "Linux": "linux"}[platform.system()]
    arch = {"amd64": "x64", "x86_64": "x64", "aarch64": "arm64", "arm64": "arm64"}[
        platform.machine().lower()
    ]
    if target != f"{system}-{arch}":
        raise SystemExit(f"Runner architecture does not match {target}")

    base = Path("target/release")
    dist = Path("target/dist")
    dist.mkdir(exist_ok=True)
    name = f"sql-studio-v{value}-{target}"
    executable = "sql-studio.exe" if system == "windows" else "sql-studio"
    with tempfile.TemporaryDirectory() as temp:
        stage = Path(temp) / name
        stage.mkdir()
        for path in [
            "README.md", ICON, ICON.with_suffix(".svg"), "docs/studio.png", "docs/dark.png",
            "docs/WarpUI-LICENSE-MIT.txt", "assets/icons/LICENSE",
        ]:
            (stage / path).parent.mkdir(exist_ok=True, parents=True)
            shutil.copy2(path, stage / path)
        folder = resources = stage
        if system == "macos":
            app = stage / "SQL Studio.app"
            folder = app / "Contents/MacOS"
            folder.mkdir(parents=True)
            info = {
                "CFBundleName": "SQL Studio",
                "CFBundleExecutable": executable,
                "CFBundleIdentifier": APP_ID,
                "CFBundleIconFile": "sql-studio.icns",
                "CFBundleVersion": value.split("-")[0].split("+")[0],
                "CFBundleShortVersionString": value.split("-")[0].split("+")[0],
                "CFBundlePackageType": "APPL",
                "LSMinimumSystemVersion": os.environ["MACOSX_DEPLOYMENT_TARGET"],
                "NSHighResolutionCapable": True,
            }
            (app / "Contents/Info.plist").write_bytes(plistlib.dumps(info))
            resources = app / "Contents/Resources"
            resources.mkdir()
            shutil.copy2("assets/app/sql-studio.icns", resources / info["CFBundleIconFile"])
        if system == "linux":
            desktop = stage / "share/applications" / f"{APP_ID}.desktop"
            icon = stage / "share/icons/hicolor/512x512/apps" / f"{APP_ID}.png"
            desktop.parent.mkdir(parents=True)
            icon.parent.mkdir(parents=True)
            shutil.copy2(Path("assets/linux") / desktop.name, desktop)
            shutil.copy2(ICON, icon)
            subprocess.run(["desktop-file-validate", desktop], check=True)
        shutil.copy2(base / executable, folder / executable)
        # Managed assemblies are resources for the external .NET host. macOS
        # expects only native signed executables inside Contents/MacOS.
        driver = resources / "driver"
        shutil.copytree(base / "driver", driver, ignore=shutil.ignore_patterns("*.pdb", ".inputs"))
        subprocess.run(["dotnet", driver / "SqlBridge.dll", "--check-auth"], check=True)
        if system == "macos":
            subprocess.run(["codesign", "--force", "--sign", "-", app], check=True)
            subprocess.run(["codesign", "--verify", app], check=True)
        if system == "linux":
            archive = dist / f"{name}.tar.gz"
            with tarfile.open(archive, "w:gz") as output:
                output.add(stage, arcname=name)
            with tarfile.open(archive) as check:
                if not check.getmember(f"{name}/{executable}").mode & 0o111:
                    raise SystemExit("Missing executable bit")
        else:
            archive = dist / f"{name}.zip"
            shutil.make_archive(str(dist / name), "zip", temp, name)
            with zipfile.ZipFile(archive) as check:
                if check.testzip() or (folder / executable).relative_to(temp).as_posix() not in check.namelist():
                    raise SystemExit("Invalid ZIP archive")
        print(f"Verified {archive}")


if __name__ == "__main__":
    value = version()
    if sys.argv[1:] == ["version"]:
        print(f"v{value}")
        if "GITHUB_OUTPUT" in os.environ:
            with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
                print(f"tag=v{value}", file=output)
    elif len(sys.argv) == 3 and sys.argv[1] == "package":
        package(sys.argv[2], value)
    else:
        raise SystemExit("Expected 'version' or 'package <platform>-<arch>'")
